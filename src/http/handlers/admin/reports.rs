//! Readers' reports of posts and comments: the moderators' queue, where each report is dismissed,
//! or its post or comment hidden or deleted. Acting on one report closes every open report on the
//! same post or comment.

use std::collections::HashMap;

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use super::table::{self, TableQuery};
use super::{comments, posts};
use crate::http::handlers::{post_comments, posts as public_posts};
use crate::models::{AdminPolicy, Post, PostComment, Report, ReportableType, Resolution, User};

#[laravel::query]
#[derive(Serialize)]
pub struct ReportFilter {
    /// `open` (the default) or `resolved`.
    #[default]
    status: String,
}

impl ReportFilter {
    fn resolved(&self) -> bool {
        self.status == "resolved"
    }
}

#[derive(Serialize)]
struct ReportRow {
    id: u64,
    kind: ReportableType,
    reason: &'static str,
    details: Option<String>,
    reporter: String,
    /// The post's title, or the start of the comment. `None` once it has been deleted.
    target: Option<String>,
    target_url: Option<String>,
    target_author: Option<String>,
    target_hidden: bool,
    created_at: String,
    resolution: Option<Resolution>,
    resolved_at: Option<String>,
}

pub async fn index(Query(query): Query<TableQuery>, Query(filter): Query<ReportFilter>) -> laravel::Result<Page> {
    let reports = Report::query()
        .with(Report::reporter)
        .filter(if filter.resolved() {
            Report::resolved_at.is_not_null()
        } else {
            Report::resolved_at.is_null()
        })
        .order_by(if filter.resolved() {
            Report::resolved_at.desc()
        } else {
            Report::created_at.asc()
        })
        .order_by(Report::id)
        .paginate(query.per_page())
        .await?
        .with_query_string();

    let ids = |kind| -> Vec<u64> {
        reports
            .items()
            .iter()
            .filter(|report| report.reportable_type == kind)
            .map(|report| report.reportable_id)
            .collect()
    };
    let posts: HashMap<u64, Post> = Post::query()
        .with(Post::user)
        .filter(Post::id.is_in(ids(ReportableType::Post)))
        .get()
        .await?
        .into_iter()
        .map(|post| (post.id, post))
        .collect();
    let comments: HashMap<u64, PostComment> = PostComment::query()
        .with((PostComment::user, PostComment::post))
        .filter(PostComment::id.is_in(ids(ReportableType::Comment)))
        .get()
        .await?
        .into_iter()
        .map(|comment| (comment.id, comment))
        .collect();

    let reports = reports.map(|report| {
        let (target, target_url, target_author, target_hidden) = match report.reportable_type {
            ReportableType::Post => posts
                .get(&report.reportable_id)
                .map_or((None, None, None, false), |post| {
                    (
                        Some(post.title.clone()),
                        Some(format!("/posts/{}", post.slug)),
                        Some(post.user.name.clone()),
                        post.is_hidden(),
                    )
                }),
            ReportableType::Comment => {
                comments
                    .get(&report.reportable_id)
                    .map_or((None, None, None, false), |comment| {
                        (
                            Some(comments::summary(comment)),
                            Some(format!("/posts/{}#comment-{}", comment.post.slug, comment.id)),
                            Some(comment.user.name.clone()),
                            comment.hidden_at.is_some(),
                        )
                    })
            }
        };
        ReportRow {
            id: report.id,
            kind: report.reportable_type,
            reason: report.reason.label(),
            details: report.details,
            reporter: report.reporter.name.clone(),
            target,
            target_url,
            target_author,
            target_hidden,
            created_at: table::since(report.created_at),
            resolution: report.resolution,
            resolved_at: report.resolved_at.map(table::date_time),
        }
    });

    Ok(inertia::render(
        "admin/reports/Index",
        props! { reports, filter, table => query },
    ))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Dismiss,
    Hide,
    Delete,
}

#[laravel::input]
#[validate(authorize(AdminPolicy::access_panel))]
pub struct ReportAction {
    action: Action,
}

pub async fn update(
    Authenticated(moderator): Authenticated<User>,
    report: Report,
    Valid(input): Valid<ReportAction>,
) -> laravel::Result<Redirect> {
    let (kind, id) = (report.reportable_type, report.reportable_id);
    let toast = match input.action {
        Action::Dismiss => {
            Report::resolve(kind, id, Resolution::Dismissed, Some(&moderator)).await?;
            "Dismissed"
        }
        Action::Hide => {
            match kind {
                ReportableType::Post => posts::set_hidden(Post::find_or_fail(id).await?, true, &moderator).await?,
                ReportableType::Comment => {
                    comments::set_hidden(PostComment::find_or_fail(id).await?, true, &moderator).await?;
                }
            }
            "Hidden"
        }
        Action::Delete => {
            match kind {
                ReportableType::Post => public_posts::delete(&Post::find_or_fail(id).await?, Some(&moderator)).await?,
                ReportableType::Comment => {
                    post_comments::delete(PostComment::find_or_fail(id).await?, Some(&moderator)).await?;
                }
            }
            "Deleted"
        }
    };

    inertia::flash("toast", toast)?;
    Ok(Redirect::back())
}
