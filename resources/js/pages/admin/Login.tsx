import { Head, useForm, usePage } from '@inertiajs/react';
import { EyeIcon, EyeSlashIcon } from '@heroicons/react/20/solid';
import { useState } from 'react';
import { Button, Field, inputClass } from '../../components/admin/ui';

/** Filament's login page: a centered card with the brand, email, password, and "Remember me". */
export default function Login() {
    const { name } = usePage().props;
    const form = useForm({ email: '', password: '', remember: false });
    const [reveal, setReveal] = useState(false);

    return (
        <div className="flex min-h-screen items-center justify-center bg-zinc-50 px-4 py-12 font-admin text-zinc-950 antialiased">
            <Head title={`Login - ${name}`} />
            <main className="w-full max-w-lg rounded-xl bg-white px-6 py-12 shadow-sm ring-1 ring-zinc-950/5 sm:px-12">
                <div className="mb-8 text-center">
                    <p className="text-xl font-bold tracking-tight">{name}</p>
                    <h1 className="mt-4 text-2xl font-bold tracking-tight">Sign in</h1>
                </div>
                <form
                    className="grid gap-y-6"
                    onSubmit={(event) => {
                        event.preventDefault();
                        form.post('/admin/login', { onFinish: () => form.reset('password') });
                    }}
                >
                    <Field label="Email address" required error={form.errors.email} htmlFor="email">
                        <input
                            id="email"
                            type="email"
                            autoComplete="username"
                            autoFocus
                            required
                            value={form.data.email}
                            onChange={(event) => form.setData('email', event.target.value)}
                            className={inputClass(form.errors.email)}
                        />
                    </Field>
                    <Field label="Password" required error={form.errors.password} htmlFor="password">
                        <div className="flex">
                            <input
                                id="password"
                                type={reveal ? 'text' : 'password'}
                                autoComplete="current-password"
                                required
                                value={form.data.password}
                                onChange={(event) => form.setData('password', event.target.value)}
                                className={inputClass(form.errors.password, 'rounded-e-none')}
                            />
                            <button
                                type="button"
                                aria-label={reveal ? 'Hide password' : 'Show password'}
                                onClick={() => setReveal(!reveal)}
                                className="rounded-e-lg px-3 text-zinc-500 shadow-sm ring-1 ring-zinc-950/10"
                            >
                                {reveal ? <EyeSlashIcon className="size-5" /> : <EyeIcon className="size-5" />}
                            </button>
                        </div>
                    </Field>
                    <label className="flex items-center gap-3 text-sm font-medium">
                        <input
                            type="checkbox"
                            checked={form.data.remember}
                            onChange={(event) => form.setData('remember', event.target.checked)}
                            className="size-4 rounded accent-amber-500"
                        />
                        Remember me
                    </label>
                    <Button type="submit" disabled={form.processing} className="w-full">
                        Sign in
                    </Button>
                </form>
            </main>
        </div>
    );
}
