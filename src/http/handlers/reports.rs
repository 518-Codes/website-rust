//! A reader reporting a post or comment to the moderators, who see it in `/admin/reports`.

use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{Post, PostComment, PostPolicy, Report, ReportReason, ReportableType, User};
use crate::services::discord;

#[laravel::input]
#[validate(authenticated)]
pub struct NewReport {
    reportable_type: ReportableType,
    reportable_id: u64,
    reason: ReportReason,
    #[validate(max_length(1000))]
    details: Option<String>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<NewReport>,
) -> laravel::Result<Redirect> {
    let post = match input.reportable_type {
        ReportableType::Post => Post::find_or_fail(input.reportable_id).await?,
        ReportableType::Comment => {
            let comment = PostComment::find_or_fail(input.reportable_id).await?;
            Post::find_or_fail(comment.post_id).await?
        }
    };
    laravel::abort_unless(user.can(PostPolicy::view, &post).await?, 404)?;

    let already = Report::query()
        .filter(
            Report::reporter_id.eq(user.id)
                & Report::reportable_type.eq(input.reportable_type)
                & Report::reportable_id.eq(input.reportable_id),
        )
        .exists()
        .await?;
    if already {
        invalid!(reason => "You already reported this. The moderators will take a look.");
    }

    let report = create!(Report {
        reporter_id: user.id,
        reportable_type: input.reportable_type,
        reportable_id: input.reportable_id,
        reason: input.reason,
        details: input.details.filter(|details| !details.trim().is_empty()),
    })
    .await?;
    alert_moderators(&report, &post, &user).await;

    Ok(Redirect::to(format!("/posts/{}", post.slug)).with("status", "Thanks. The moderators will take a look."))
}

/// Posts the report to the organizers' Discord.
async fn alert_moderators(report: &Report, post: &Post, reporter: &User) {
    let what = match report.reportable_type {
        ReportableType::Post => "post",
        ReportableType::Comment => "comment",
    };
    let embed = serde_json::json!({
        "title": "New report",
        "color": 0xFF3DAA,
        "url": laravel::url::to("/admin/reports"),
        "fields": [
            { "name": "What", "value": format!("A {what} on \"{}\"", post.title), "inline": false },
            { "name": "Reason", "value": report.reason.label(), "inline": true },
            { "name": "Reported by", "value": reporter.name, "inline": true },
        ],
    });
    discord::send_embed("🚩 A reader reported something on the forum.", embed).await;
}
