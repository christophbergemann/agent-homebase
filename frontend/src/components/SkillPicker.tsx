import { Checkbox } from "./ui";
import type { Skill } from "../types";

interface SkillPickerProps {
  skills: Skill[] | undefined;
  isLoading: boolean;
  isError: boolean;
  error: unknown;
  selected: string[];
  onToggle: (name: string) => void;
}

export function SkillPicker({
  skills,
  isLoading,
  isError,
  error,
  selected,
  onToggle,
}: SkillPickerProps) {
  return (
    <div>
      {isLoading && <p className="text-sm text-slate-500">Loading skills…</p>}
      {isError && (
        <p className="text-sm text-rose-300">
          Could not load skills: {String(error)}
        </p>
      )}
      {skills && skills.length === 0 && (
        <p className="rounded-lg border border-slate-800 bg-slate-950/50 px-3 py-2 text-sm text-slate-500">
          No skills are installed.
        </p>
      )}
      <div className="grid gap-2 sm:grid-cols-2">
        {skills?.map((skill) => {
          const isSelected = selected.includes(skill.name);
          const optionalOnly = skill.secrets.every((secret) => !secret.required);
          const status = skill.useKey
            ? "Key in use"
            : skill.configured
              ? optionalOnly
                ? "Keyless"
                : "Ready"
              : "Key needed";
          return (
            <div
              key={skill.name}
              onClick={() => onToggle(skill.name)}
              className={`cursor-pointer rounded-lg border px-3 py-2 transition-colors ${
                isSelected
                  ? "border-cyan-700 bg-cyan-950/30"
                  : "border-slate-800 bg-slate-950/40 hover:border-slate-700"
              }`}
            >
              <div className="flex items-start gap-2">
                <Checkbox
                  aria-label={`Toggle ${skill.name} skill`}
                  checked={isSelected}
                  onCheckedChange={() => onToggle(skill.name)}
                  onClick={(event) => event.stopPropagation()}
                  className="mt-1"
                />
                <div className="min-w-0">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="text-sm font-medium text-slate-200">
                      {skill.name}
                    </span>
                    <span
                      className={`rounded-full border px-1.5 py-0.5 text-[10px] ${
                        skill.configured
                          ? "border-emerald-800 bg-emerald-950/50 text-emerald-300"
                          : "border-amber-800 bg-amber-950/40 text-amber-300"
                      }`}
                    >
                      {status}
                    </span>
                  </div>
                  <p className="mt-1 text-xs text-slate-500">
                    {skill.description}
                  </p>
                </div>
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
}
