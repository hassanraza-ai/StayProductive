// Versioned selector pack for per-surface web blocking.
//
// URL matching is pure and testable in Node. The DOM half only interprets the
// selectors; when a pack goes stale the caller reports `Degraded` for that
// surface instead of silently allowing it.
(function (root, factory) {
  const api = factory();
  if (typeof module === "object" && module.exports) module.exports = api;
  root.StayProductiveSurfaces = api;
})(globalThis, function () {
  const VERSION = 1;

  // Stable structural signals, not pixel heuristics. Hosts exclude `www` so a
  // single entry covers both forms.
  const PACK = {
    shorts: {
      hosts: ["youtube.com", "m.youtube.com", "music.youtube.com"],
      path: /^\/shorts\/[^/?#]+/,
      selectors: ["ytd-shorts", "ytd-reel-shelf-renderer", "[data-testid='shorts-player']"],
    },
    reels: {
      hosts: ["instagram.com", "facebook.com", "m.facebook.com"],
      path: /^\/(?:reels?|reel)\//,
      selectors: ["[data-pagelet='Reels']", "[data-testid='reels-viewer']", "div[role='dialog']"],
    },
    stories: {
      hosts: ["instagram.com", "facebook.com"],
      path: /^\/stories\//,
      selectors: ["[data-testid='story-viewer']", "div[aria-label='Story']"],
    },
    spotlight: {
      hosts: ["snapchat.com"],
      path: /^\/spotlight\//,
      selectors: ["[data-testid='spotlight-viewer']", "div[aria-label='Spotlight']"],
    },
    foryou: {
      hosts: ["tiktok.com", "vm.tiktok.com"],
      path: /^\/(?:foryou|for-you)\/?(?:\?|$)/,
      selectors: ["[data-e2e='recommend-list']", "[data-e2e='feed-container']"],
    },
  };

  function parse(raw) {
    try {
      return new URL(raw);
    } catch (_error) {
      return null;
    }
  }

  function bareHost(value) {
    return String(value || "")
      .toLowerCase()
      .replace(/^www\./, "");
  }

  /** The enabled surface whose URL pattern matches, or null. */
  function matchSurface(rawUrl, enabled) {
    const parsed = parse(rawUrl);
    if (!parsed || !Array.isArray(enabled)) return null;
    const host = bareHost(parsed.hostname);
    for (const kind of enabled) {
      const rule = PACK[kind];
      if (!rule) continue;
      if (!rule.hosts.some((entry) => bareHost(entry) === host)) continue;
      if (rule.path.test(parsed.pathname + (kind === "foryou" ? parsed.search : ""))) {
        return kind;
      }
    }
    return null;
  }

  /** Selectors for a kind, in priority order. */
  function selectorsFor(kind) {
    return (PACK[kind] && PACK[kind].selectors) || [];
  }

  /** A degraded report when a matched surface has no known DOM anchor. */
  function degradationFor(kind, elementFound) {
    return elementFound ? null : { kind: kind, version: VERSION, status: "Degraded" };
  }

  function enabledFromPolicy(policy) {
    if (!policy || !Array.isArray(policy.surfaces)) return [];
    return policy.surfaces
      .filter((entry) => entry && entry.enabled && PACK[entry.kind])
      .map((entry) => entry.kind);
  }

  return {
    VERSION: VERSION,
    PACK: PACK,
    kinds: Object.keys(PACK),
    matchSurface: matchSurface,
    selectorsFor: selectorsFor,
    degradationFor: degradationFor,
    enabledFromPolicy: enabledFromPolicy,
  };
});
