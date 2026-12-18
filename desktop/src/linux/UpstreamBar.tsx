import { openUrl } from "../lib/open";
import { useUpstreamVersion } from "./upstream";

/** Linux replacement for UpdateBar: says upstream has a newer release. */
export function UpstreamBar() {
  const version = useUpstreamVersion();
  if (!version) return null;
  return (
    <div className="no-drag flex items-center gap-2 border-t border-separator bg-rail px-3 py-1.5 text-[12px] motion-safe:animate-row-in">
      <span className="min-w-0 flex-1 truncate text-left text-primary">
        {`LAAB ${version} ออกแล้วที่ upstream — merge เข้า fork ของคุณ`}
      </span>
      <button
        className="h-6 shrink-0 rounded-md bg-line-green px-2.5 text-[12px] font-medium text-white transition-transform duration-150 ease-out active:scale-[0.96]"
        onClick={() => openUrl(`https://github.com/softnetics/laab/releases/tag/v${version}`)}
      >
        ดูรีลีส
      </button>
    </div>
  );
}
