import { useState } from "react";
import { api } from "../api";
import {
  Dialog,
  DialogFullscreenContent,
  DialogTitle,
} from "./ui";

function SiteFrame({
  src,
  expanded,
  onLoaded,
}: {
  src: string;
  expanded: boolean;
  onLoaded: () => void;
}) {
  const [loaded, setLoaded] = useState(false);

  return (
    <div className={expanded ? "relative min-h-0 flex-1" : "relative"}>
      <iframe
        title="Run site"
        src={src}
        sandbox="allow-scripts allow-downloads"
        referrerPolicy="no-referrer"
        loading="lazy"
        onLoad={() => {
          setLoaded(true);
          onLoaded();
        }}
        className={
          expanded
            ? "h-full w-full rounded-lg border border-slate-700 bg-white"
            : "h-[min(70vh,48rem)] w-full rounded-lg border border-slate-700 bg-white"
        }
      />
      {!loaded && (
        <div className="pointer-events-none absolute inset-0 grid place-items-center rounded-lg bg-slate-950/70 text-sm text-slate-300">
          Loading site…
        </div>
      )}
    </div>
  );
}

export function SitePreview({ runId }: { runId: string }) {
  const [expanded, setExpanded] = useState(false);
  const src = api.siteUrl(runId);

  const openInNewTab = (
    <a
      href={src}
      target="_blank"
      rel="noopener noreferrer"
      className="text-xs text-cyan-400 hover:underline"
    >
      Open in new tab
    </a>
  );

  return (
    <>
      <section className="rounded-xl border border-slate-800 bg-slate-900/50 p-5">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h2 className="text-xs font-semibold uppercase tracking-wide text-slate-500">
              Site
            </h2>
            <p className="mt-1 text-xs text-slate-500">
              Sandboxed preview · scripts allowed, app access blocked
            </p>
          </div>
          <div className="flex items-center gap-4">
            {openInNewTab}
            <button
              type="button"
              onClick={() => setExpanded(true)}
              className="rounded-lg border border-slate-700 px-3 py-1.5 text-sm text-slate-200 hover:border-cyan-700 hover:text-cyan-200"
            >
              Expand
            </button>
          </div>
        </div>
        <div className="mt-3">
          {!expanded && (
            <SiteFrame src={src} expanded={false} onLoaded={() => {}} />
          )}
        </div>
      </section>

      <Dialog open={expanded} onOpenChange={setExpanded}>
        <DialogFullscreenContent aria-describedby={undefined}>
          <div className="flex flex-wrap items-center justify-between gap-3 pr-20">
            <div>
              <DialogTitle className="text-sm">Run site</DialogTitle>
              <p className="mt-0.5 text-xs text-slate-500">
                Sandboxed preview · scripts allowed, app access blocked
              </p>
            </div>
            {openInNewTab}
          </div>
          {expanded && (
            <SiteFrame src={src} expanded onLoaded={() => {}} />
          )}
        </DialogFullscreenContent>
      </Dialog>
    </>
  );
}
