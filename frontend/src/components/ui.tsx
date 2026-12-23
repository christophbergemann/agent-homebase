import type { ComponentProps } from "react";
import * as CheckboxPrimitive from "@radix-ui/react-checkbox";
import * as DialogPrimitive from "@radix-ui/react-dialog";
import * as SwitchPrimitive from "@radix-ui/react-switch";
import * as TabsPrimitive from "@radix-ui/react-tabs";
import * as ToggleGroupPrimitive from "@radix-ui/react-toggle-group";

function CheckIcon() {
  return (
    <svg viewBox="0 0 16 16" aria-hidden="true" className="h-3 w-3">
      <path
        d="M3 8.5 6.2 11.5 13 4.5"
        fill="none"
        stroke="currentColor"
        strokeWidth="2"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}

export function Checkbox({
  className = "",
  ...props
}: ComponentProps<typeof CheckboxPrimitive.Root>) {
  return (
    <CheckboxPrimitive.Root
      className={`grid h-4 w-4 shrink-0 place-items-center rounded border border-slate-600 bg-slate-950 text-slate-950 outline-none transition-colors data-[state=checked]:border-cyan-500 data-[state=checked]:bg-cyan-500 focus-visible:ring-2 focus-visible:ring-cyan-700 ${className}`}
      {...props}
    >
      <CheckboxPrimitive.Indicator>
        <CheckIcon />
      </CheckboxPrimitive.Indicator>
    </CheckboxPrimitive.Root>
  );
}

export function Switch({
  className = "",
  ...props
}: ComponentProps<typeof SwitchPrimitive.Root>) {
  return (
    <SwitchPrimitive.Root
      className={`relative h-5 w-9 shrink-0 rounded-full border border-slate-700 bg-slate-800 outline-none transition-colors data-[state=checked]:border-cyan-600 data-[state=checked]:bg-cyan-700 focus-visible:ring-2 focus-visible:ring-cyan-800 ${className}`}
      {...props}
    >
      <SwitchPrimitive.Thumb className="block h-3.5 w-3.5 translate-x-0.5 rounded-full bg-slate-300 transition-transform data-[state=checked]:translate-x-[18px] data-[state=checked]:bg-slate-950" />
    </SwitchPrimitive.Root>
  );
}

export const Tabs = TabsPrimitive.Root;

export function TabsList({
  className = "",
  ...props
}: ComponentProps<typeof TabsPrimitive.List>) {
  return (
    <TabsPrimitive.List
      className={`flex items-center gap-1 border-b border-slate-800 ${className}`}
      {...props}
    />
  );
}

export function TabsTrigger({
  className = "",
  ...props
}: ComponentProps<typeof TabsPrimitive.Trigger>) {
  return (
    <TabsPrimitive.Trigger
      className={`-mb-px border-b-2 border-transparent px-3 py-2 text-sm font-medium text-slate-500 outline-none transition-colors hover:text-slate-300 data-[state=active]:border-cyan-500 data-[state=active]:text-white focus-visible:ring-2 focus-visible:ring-cyan-800 ${className}`}
      {...props}
    />
  );
}

export function TabsContent({
  className = "",
  ...props
}: ComponentProps<typeof TabsPrimitive.Content>) {
  return (
    <TabsPrimitive.Content
      className={`outline-none focus-visible:ring-2 focus-visible:ring-cyan-900 ${className}`}
      {...props}
    />
  );
}

export const ToggleGroup = ToggleGroupPrimitive.Root;

export function ToggleGroupItem({
  className = "",
  ...props
}: ComponentProps<typeof ToggleGroupPrimitive.Item>) {
  return (
    <ToggleGroupPrimitive.Item
      className={`rounded-md px-2.5 py-1 text-xs font-medium text-slate-500 outline-none transition-colors hover:bg-slate-800/60 hover:text-slate-300 data-[state=on]:bg-cyan-950 data-[state=on]:text-cyan-200 focus-visible:ring-2 focus-visible:ring-cyan-800 ${className}`}
      {...props}
    />
  );
}

export const Dialog = DialogPrimitive.Root;
export const DialogTrigger = DialogPrimitive.Trigger;

export function DialogContent({
  className = "",
  children,
  ...props
}: ComponentProps<typeof DialogPrimitive.Content>) {
  return (
    <DialogPrimitive.Portal>
      <DialogPrimitive.Overlay className="fixed inset-0 z-40 bg-black/75 backdrop-blur-sm" />
      <DialogPrimitive.Content
        className={`fixed left-1/2 top-1/2 z-50 max-h-[90vh] w-[min(94vw,42rem)] -translate-x-1/2 -translate-y-1/2 overflow-y-auto rounded-xl border border-slate-700 bg-slate-900 p-5 shadow-2xl shadow-black/60 outline-none ${className}`}
        {...props}
      >
        {children}
        <DialogPrimitive.Close className="absolute right-4 top-4 rounded-md px-2 py-1 text-xs text-slate-500 transition-colors hover:bg-slate-800 hover:text-slate-200">
          Close
        </DialogPrimitive.Close>
      </DialogPrimitive.Content>
    </DialogPrimitive.Portal>
  );
}

export function DialogFullscreenContent({
  className = "",
  children,
  ...props
}: ComponentProps<typeof DialogPrimitive.Content>) {
  return (
    <DialogPrimitive.Portal>
      <DialogPrimitive.Overlay className="fixed inset-0 z-40 bg-black/80 backdrop-blur-sm" />
      <DialogPrimitive.Content
        className={`fixed inset-3 z-50 flex flex-col gap-3 overflow-hidden rounded-xl border border-slate-700 bg-slate-950 p-4 shadow-2xl shadow-black/70 outline-none sm:inset-6 ${className}`}
        {...props}
      >
        {children}
        <DialogPrimitive.Close className="absolute right-4 top-4 rounded-md border border-slate-700 bg-slate-900/80 px-2 py-1 text-xs text-slate-400 transition-colors hover:border-slate-500 hover:text-slate-100">
          Close
        </DialogPrimitive.Close>
      </DialogPrimitive.Content>
    </DialogPrimitive.Portal>
  );
}

export function DialogTitle({
  className = "",
  ...props
}: ComponentProps<typeof DialogPrimitive.Title>) {
  return (
    <DialogPrimitive.Title
      className={`text-base font-semibold text-slate-100 ${className}`}
      {...props}
    />
  );
}

export function DialogDescription({
  className = "",
  ...props
}: ComponentProps<typeof DialogPrimitive.Description>) {
  return (
    <DialogPrimitive.Description
      className={`mt-1 text-sm text-slate-400 ${className}`}
      {...props}
    />
  );
}
