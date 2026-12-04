/** An on/off switch for the Settings page: a real checkbox announced as a switch,
 * so the keyboard (Space) and screen readers work as with any tick box, and the
 * visible label is its name. */
export function Switch({label, value, onChange, disabled = false}: {label: string; value: boolean; onChange: (value: boolean) => void; disabled?: boolean}) {
  return <label className="switch-line"><span className="switch-label">{label}</span><input type="checkbox" role="switch" className="switch" checked={value} disabled={disabled} aria-disabled={disabled || undefined} onChange={event => onChange(event.target.checked)}/></label>;
}
