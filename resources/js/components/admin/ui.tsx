// The admin panel's building blocks, styled after Filament's (gray is zinc, primary is amber).
import { TrashIcon, XMarkIcon } from '@heroicons/react/24/outline';
import { type ComponentProps, type ReactNode, useEffect, useId } from 'react';
import type { MeetupStatus } from '../../types/admin';

export function cx(...classes: (string | false | null | undefined)[]): string {
    return classes.filter(Boolean).join(' ');
}

type ButtonColor = 'primary' | 'danger' | 'gray';

const buttonColors: Record<ButtonColor, string> = {
    primary: 'bg-amber-400 text-amber-950 hover:bg-amber-300 focus-visible:ring-amber-500/50',
    danger: 'bg-red-600 text-white hover:bg-red-500 focus-visible:ring-red-500/50',
    gray: 'bg-white text-zinc-950 ring-1 ring-zinc-950/10 hover:bg-zinc-50 focus-visible:ring-amber-500/50',
};

export function buttonClass(color: ButtonColor = 'primary', className?: string): string {
    return cx(
        'inline-flex items-center justify-center gap-1.5 rounded-lg px-3 py-2 text-sm font-semibold shadow-sm outline-none transition focus-visible:ring-2 disabled:pointer-events-none disabled:opacity-70',
        buttonColors[color],
        className,
    );
}

export function Button({
    color = 'primary',
    className,
    type = 'button',
    ...props
}: ComponentProps<'button'> & { color?: ButtonColor }) {
    return <button type={type} className={buttonClass(color, className)} {...props} />;
}

/** Filament's `badge()` colors for a meetup's status (`MeetupStatus::color()`). */
const statusColors: Record<MeetupStatus, string> = {
    draft: 'bg-zinc-50 text-zinc-600 ring-zinc-600/10',
    published: 'bg-green-50 text-green-600 ring-green-600/10',
    cancelled: 'bg-red-50 text-red-600 ring-red-600/10',
};

export function StatusBadge({ status }: { status: MeetupStatus }) {
    return (
        <span
            className={cx(
                'inline-flex min-w-6 items-center rounded-md px-1.5 py-0.5 text-xs font-medium ring-1 ring-inset',
                statusColors[status],
            )}
        >
            {status}
        </span>
    );
}

export function Section({
    heading,
    children,
    className,
}: {
    heading?: ReactNode;
    children: ReactNode;
    className?: string;
}) {
    return (
        <section className={cx('rounded-xl bg-white shadow-sm ring-1 ring-zinc-950/5', className)}>
            {heading && (
                <header className="border-b border-zinc-100 px-6 py-4">
                    <h2 className="text-base font-semibold text-zinc-950">{heading}</h2>
                </header>
            )}
            <div className="p-6">{children}</div>
        </section>
    );
}

export function Field({
    label,
    required,
    error,
    helper,
    children,
    className,
    htmlFor,
}: {
    label: ReactNode;
    required?: boolean;
    error?: string;
    helper?: ReactNode;
    children: ReactNode;
    className?: string;
    htmlFor?: string;
}) {
    return (
        <div className={cx('grid min-w-0 content-start gap-y-2', className)}>
            <label htmlFor={htmlFor} className="text-sm font-medium text-zinc-950">
                {label}
                {required && <sup className="font-medium text-red-600">*</sup>}
            </label>
            {children}
            {helper && <p className="text-sm text-zinc-500">{helper}</p>}
            {error && <p className="text-sm text-red-600">{error}</p>}
        </div>
    );
}

export function inputClass(error?: string, className?: string): string {
    return cx(
        'block w-full min-w-0 rounded-lg border-none bg-white px-3 py-1.5 text-sm text-zinc-950 shadow-sm ring-1 outline-none transition placeholder:text-zinc-400 focus:ring-2 disabled:bg-zinc-50 disabled:text-zinc-500',
        error ? 'ring-red-600 focus:ring-red-600' : 'ring-zinc-950/10 focus:ring-amber-500',
        className,
    );
}

type TextFieldProps = Omit<ComponentProps<'input'>, 'onChange'> & {
    label: ReactNode;
    error?: string;
    helper?: ReactNode;
    onChange: (value: string) => void;
    fieldClassName?: string;
};

export function TextField({ label, error, helper, required, onChange, fieldClassName, id, ...props }: TextFieldProps) {
    const generated = useId();
    const inputId = id ?? generated;

    return (
        <Field
            label={label}
            required={required}
            error={error}
            helper={helper}
            className={fieldClassName}
            htmlFor={inputId}
        >
            <input
                id={inputId}
                required={required}
                className={inputClass(error)}
                onChange={(event) => onChange(event.target.value)}
                {...props}
            />
        </Field>
    );
}

export function SelectField({
    label,
    value,
    onChange,
    error,
    helper,
    required,
    children,
}: {
    label: ReactNode;
    value: string | number;
    onChange: (value: string) => void;
    error?: string;
    helper?: ReactNode;
    required?: boolean;
    children: ReactNode;
}) {
    const id = useId();

    return (
        <Field label={label} required={required} error={error} helper={helper} htmlFor={id}>
            <select
                id={id}
                value={value}
                required={required}
                onChange={(event) => onChange(event.target.value)}
                className={inputClass(error, 'admin-select')}
            >
                {children}
            </select>
        </Field>
    );
}

export function Toggle({
    label,
    checked,
    onChange,
}: {
    label: ReactNode;
    checked: boolean;
    onChange: (checked: boolean) => void;
}) {
    const id = useId();

    return (
        <div className="flex items-center gap-3">
            <button
                id={id}
                type="button"
                role="switch"
                aria-checked={checked}
                onClick={() => onChange(!checked)}
                className={cx(
                    'relative inline-flex h-6 w-11 shrink-0 rounded-full border-2 border-transparent outline-none transition focus-visible:ring-2 focus-visible:ring-amber-500/50',
                    checked ? 'bg-amber-500' : 'bg-zinc-200',
                )}
            >
                <span
                    className={cx(
                        'pointer-events-none inline-block size-5 rounded-full bg-white shadow ring-0 transition',
                        checked ? 'translate-x-5' : 'translate-x-0',
                    )}
                />
            </button>
            <label htmlFor={id} className="text-sm font-medium text-zinc-950">
                {label}
            </label>
        </div>
    );
}

export function Modal({
    open,
    onClose,
    children,
    wide,
}: {
    open: boolean;
    onClose: () => void;
    children: ReactNode;
    wide?: boolean;
}) {
    useEffect(() => {
        if (!open) return;
        const close = (event: KeyboardEvent) => event.key === 'Escape' && onClose();
        window.addEventListener('keydown', close);
        return () => window.removeEventListener('keydown', close);
    }, [open, onClose]);

    if (!open) return null;

    return (
        <div
            className="fixed inset-0 z-40 flex items-end justify-center p-4 sm:items-start sm:pt-44"
            role="dialog"
            aria-modal="true"
        >
            <div className="fixed inset-0 bg-zinc-950/50" onClick={onClose} />
            <div
                className={cx(
                    'relative w-full rounded-xl bg-white shadow-xl ring-1 ring-zinc-950/5',
                    wide ? 'max-w-4xl' : 'max-w-md',
                )}
            >
                <button
                    type="button"
                    aria-label="Close"
                    onClick={onClose}
                    className="absolute end-4 top-4 text-zinc-400 hover:text-zinc-500"
                >
                    <XMarkIcon className="size-6" />
                </button>
                {children}
            </div>
        </div>
    );
}

/**
 * Filament's confirmation modal. A delete is centered, with a trash icon and Cancel / Delete; any
 * other action (such as "Duplicate to next week") is a wide, left-aligned modal with the confirm
 * button first, as Filament lays them out.
 */
export function ConfirmModal({
    open,
    onClose,
    onConfirm,
    heading,
    description = 'Are you sure you would like to do this?',
    confirmLabel = 'Delete',
    color = 'danger',
    processing,
}: {
    open: boolean;
    onClose: () => void;
    onConfirm: () => void;
    heading: ReactNode;
    description?: ReactNode;
    confirmLabel?: string;
    color?: ButtonColor;
    processing?: boolean;
}) {
    if (color !== 'danger') {
        return (
            <Modal open={open} onClose={onClose} wide>
                <div className="px-6 pt-6 pe-14">
                    <h2 className="text-base font-semibold text-zinc-950">{heading}</h2>
                    <p className="mt-2 text-sm text-zinc-500">{description}</p>
                </div>
                <div className="flex flex-wrap gap-3 p-6">
                    <Button color={color} onClick={onConfirm} disabled={processing}>
                        {confirmLabel}
                    </Button>
                    <Button color="gray" onClick={onClose}>
                        Cancel
                    </Button>
                </div>
            </Modal>
        );
    }

    return (
        <Modal open={open} onClose={onClose}>
            <div className="flex flex-col items-center px-6 pt-6 text-center">
                <div className="mb-5 flex size-12 items-center justify-center rounded-full bg-red-100 text-red-600">
                    <TrashIcon className="size-6" />
                </div>
                <h2 className="text-base font-semibold text-zinc-950">{heading}</h2>
                <p className="mt-2 text-sm text-zinc-500">{description}</p>
            </div>
            <div className="grid grid-cols-2 gap-3 p-6">
                <Button color="gray" onClick={onClose}>
                    Cancel
                </Button>
                <Button color="danger" onClick={onConfirm} disabled={processing}>
                    {confirmLabel}
                </Button>
            </div>
        </Modal>
    );
}
