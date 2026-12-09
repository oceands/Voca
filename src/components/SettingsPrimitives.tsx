import React from 'react';

interface SectionPanelProps {
  title: string;
  description?: string;
  rightSlot?: React.ReactNode;
  children: React.ReactNode;
}

export const SectionPanel: React.FC<SectionPanelProps> = ({
  title,
  description,
  rightSlot,
  children,
}) => {
  return (
    <section
      className="rounded-2xl overflow-hidden"
      style={{
        backgroundColor: 'var(--voca-surface)',
        border: '1px solid var(--voca-border)',
      }}
    >
      <div
        className="px-5 py-4 flex items-center justify-between gap-4"
        style={{ borderBottom: '1px solid var(--voca-border)' }}
      >
        <div className="min-w-0 flex-1">
          <h2 className="text-base font-semibold" style={{ color: 'var(--voca-text)' }}>
            {title}
          </h2>
          {description && (
            <p className="text-xs mt-0.5" style={{ color: 'var(--voca-text-muted)' }}>
              {description}
            </p>
          )}
        </div>
        {rightSlot && <div className="shrink-0">{rightSlot}</div>}
      </div>
      <div className="divide-y" style={{ borderColor: 'var(--voca-border)' }}>
        {children}
      </div>
    </section>
  );
};

interface SettingRowProps {
  label: string;
  description?: string;
  children: React.ReactNode;
}

export const SettingRow: React.FC<SettingRowProps> = ({ label, description, children }) => {
  return (
    <div
      className="px-5 py-3.5 flex flex-wrap items-center justify-between gap-4"
      style={{ borderColor: 'var(--voca-border)' }}
    >
      <div className="min-w-0 flex-1">
        <div className="text-sm font-medium" style={{ color: 'var(--voca-text)' }}>
          {label}
        </div>
        {description && (
          <div className="text-xs mt-0.5" style={{ color: 'var(--voca-text-muted)' }}>
            {description}
          </div>
        )}
      </div>
      <div className="shrink-0">{children}</div>
    </div>
  );
};

interface ToggleSwitchProps {
  checked: boolean;
  onChange: (checked: boolean) => void;
  label: string;
}

export const ToggleSwitch: React.FC<ToggleSwitchProps> = ({ checked, onChange, label }) => {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      onClick={() => onChange(!checked)}
      className="w-11 h-6 rounded-full p-0.5 cursor-pointer transition-colors relative"
      style={{
        backgroundColor: checked ? 'var(--voca-teal)' : 'var(--voca-surface-subtle)',
        border: checked ? '1px solid var(--voca-teal)' : '1px solid var(--voca-border-strong)',
      }}
    >
      <span
        className="block w-4.5 h-4.5 rounded-full transition-transform duration-150"
        style={{
          backgroundColor: checked ? '#0B0C0F' : 'var(--voca-text-muted)',
          transform: checked ? 'translateX(20px)' : 'translateX(0px)',
        }}
      />
    </button>
  );
};
