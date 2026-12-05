import { rgbToHex, type Rgb } from "../lib/color";

const GROUP_COLOR_PRESETS: ReadonlyArray<{
  label: string;
  color: Rgb;
}> = [
  { label: "Red", color: [220, 60, 60] },
  { label: "Green", color: [60, 180, 60] },
  { label: "Blue", color: [60, 120, 220] },
  { label: "Yellow", color: [220, 180, 50] },
  { label: "Purple", color: [160, 60, 220] },
  { label: "Cyan", color: [60, 200, 200] },
  { label: "Orange", color: [220, 130, 50] },
  { label: "Pink", color: [220, 80, 160] },
];

/** Color input with the shared preset swatches. `subject` names it for screen readers. */
export function ColorField({ value, subject, disabled = false, onChange }: { value: string; subject: string; disabled?: boolean; onChange: (hex: string) => void }) {
  return (
    <div className="group-editor-field">
      <span>Color</span>
      <div className="group-color-controls">
        <input className="group-color-picker" type="color" value={value} aria-label={`Choose ${subject} color`} disabled={disabled} onChange={(event) => onChange(event.target.value)} />
        <span className="group-color-value">{value}</span>
      </div>
      <div className="group-color-presets">
        {GROUP_COLOR_PRESETS.map((preset) => (
          <button
            key={preset.label}
            className="group-color-swatch"
            type="button"
            aria-label={`${preset.label} ${subject} color`}
            aria-pressed={value === rgbToHex(preset.color)}
            disabled={disabled}
            style={{ backgroundColor: `rgb(${preset.color.join(", ")})` }}
            onClick={() => onChange(rgbToHex(preset.color))}
          />
        ))}
      </div>
    </div>
  );
}
