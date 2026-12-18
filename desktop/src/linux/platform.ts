import "./linux.css";

/** True in LAAB's Linux window (WebKitGTK). Android is not counted. */
export const isLinux: boolean = /Linux/.test(navigator.userAgent) && !/Android/.test(navigator.userAgent);

if (isLinux) document.documentElement.dataset.platform = "linux";
