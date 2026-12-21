/*
 * Cloudflare OAuth dashboard CSS compatibility shim.
 *
 * Cloudflare's dashboard uses Tailwind CSS v4 output: CSS cascade layers
 * (@layer), oklch() colors and color-mix(). Chromium 99+ supports @layer,
 * Chromium 111+ / Safari 16.2+ support oklch()/color-mix(); older system
 * WebViews (for example PICO 4's Chromium 90, or iOS 15-16.3 WKWebView) drop
 * the whole layered stylesheet and show an unstyled login page.
 *
 * The same script is injected into the Android, iOS and macOS in-app OAuth
 * WebViews. On modern engines it detects native support and does nothing. On
 * legacy engines it fetches same-origin stylesheets, flattens @layer and
 * converts oklch()/color-mix() to rgb()/rgba(), then injects the compatible
 * CSS into the page.
 */
(function (root) {
  "use strict";

  function findMatching(s, start, openCh, closeCh) {
    openCh = openCh || "(";
    closeCh = closeCh || ")";
    var depth = 0;
    var j = start;
    var n = s.length;
    var state = "code";
    while (j < n) {
      var c = s.charAt(j);
      if (state === "code") {
        if (c === "\\") {
          j += 2;
          continue;
        }
        if (c === "/" && j + 1 < n && s.charAt(j + 1) === "*") {
          state = "comment";
          j += 2;
          continue;
        }
        if (c === '"' || c === "'") {
          state = c;
          j += 1;
          continue;
        }
        if (c === openCh) depth += 1;
        else if (c === closeCh) {
          depth -= 1;
          if (depth === 0) return j;
        }
      } else if (state === "comment") {
        if (c === "*" && j + 1 < n && s.charAt(j + 1) === "/") {
          state = "code";
          j += 2;
          continue;
        }
      } else {
        if (c === "\\") {
          j += 2;
          continue;
        }
        if (c === state) state = "code";
      }
      j += 1;
    }
    return -1;
  }

  function splitTop(s, sep) {
    var parts = [];
    var start = 0;
    var i = 0;
    var n = s.length;
    var depth = 0;
    var state = "code";
    while (i < n) {
      var c = s.charAt(i);
      if (state === "code") {
        if (c === "\\") {
          i += 2;
          continue;
        }
        if (c === "/" && i + 1 < n && s.charAt(i + 1) === "*") {
          state = "comment";
          i += 2;
          continue;
        }
        if (c === '"' || c === "'") {
          state = c;
          i += 1;
          continue;
        }
        if (c === "(" || c === "[") depth += 1;
        else if (c === ")" || c === "]") depth -= 1;
        else if (depth === 0 && c === sep) {
          parts.push(s.slice(start, i));
          start = i + 1;
        }
      } else if (state === "comment") {
        if (c === "*" && i + 1 < n && s.charAt(i + 1) === "/") {
          state = "code";
          i += 2;
          continue;
        }
      } else {
        if (c === "\\") {
          i += 2;
          continue;
        }
        if (c === state) state = "code";
      }
      i += 1;
    }
    parts.push(s.slice(start));
    return parts;
  }

  function unwrapLayers(s) {
    var out = [];
    var i = 0;
    var n = s.length;
    while (i < n) {
      var c = s.charAt(i);
      if (c === "\\") {
        out.push(s.slice(i, i + 2));
        i += 2;
        continue;
      }
      if (c === "/" && i + 1 < n && s.charAt(i + 1) === "*") {
        var ce = s.indexOf("*/", i + 2);
        if (ce < 0) ce = n - 2;
        out.push(s.slice(i, ce + 2));
        i = ce + 2;
        continue;
      }
      if (c === '"' || c === "'") {
        var q = c;
        var j = i + 1;
        while (j < n) {
          if (s.charAt(j) === "\\") {
            j += 2;
            continue;
          }
          if (s.charAt(j) === q) {
            j += 1;
            break;
          }
          j += 1;
        }
        out.push(s.slice(i, j));
        i = j;
        continue;
      }
      if (s.slice(i, i + 6) === "@layer") {
        var k = i + 6;
        var paren = 0;
        var quote = null;
        while (k < n) {
          var ch = s.charAt(k);
          if (quote) {
            if (ch === "\\") {
              k += 2;
              continue;
            }
            if (ch === quote) quote = null;
          } else if (ch === '"' || ch === "'") {
            quote = ch;
          } else if (ch === "(") {
            paren += 1;
          } else if (ch === ")" && paren > 0) {
            paren -= 1;
          } else if (paren === 0 && (ch === "{" || ch === ";")) {
            break;
          }
          k += 1;
        }
        if (k >= n) break;
        if (s.charAt(k) === ";") {
          i = k + 1;
          continue;
        }
        var end = findMatching(s, k, "{", "}");
        if (end < 0) {
          out.push(s.slice(i));
          break;
        }
        out.push(unwrapLayers(s.slice(k + 1, end)));
        i = end + 1;
        continue;
      }
      out.push(c);
      i += 1;
    }
    return out.join("");
  }

  function clamp(v, lo, hi) {
    return v < lo ? lo : v > hi ? hi : v;
  }

  function parsePctOrNum(raw) {
    var s = String(raw).trim();
    if (s.slice(-1) === "%") return parseFloat(s.slice(0, -1)) / 100;
    return parseFloat(s);
  }

  function round4(v) {
    return Math.round(v * 10000) / 10000;
  }

  function oklchToRgba(args) {
    var main = args;
    var alpha = 1;
    var slash = args.indexOf("/");
    if (slash >= 0) {
      main = args.slice(0, slash);
      var a = parseFloat(parsePctOrNum(args.slice(slash + 1)));
      if (isFinite(a)) alpha = clamp(a, 0, 1);
    }
    var parts = main.trim().split(/\s+/);
    if (parts.length < 3) return "rgb(0, 0, 0)";
    var lp = parts[0];
    var L = lp === "none" ? 0 : (lp.slice(-1) === "%" ? parseFloat(lp.slice(0, -1)) / 100 : parseFloat(lp));
    var cp = parts[1];
    var C = cp === "none" ? 0 : (cp.slice(-1) === "%" ? parseFloat(cp.slice(0, -1)) / 100 * 0.4 : parseFloat(cp));
    var hp = parts[2];
    var H = 0;
    if (hp !== "none") {
      if (hp.slice(-3) === "deg") H = parseFloat(hp.slice(0, -3));
      else if (hp.slice(-3) === "rad") H = parseFloat(hp.slice(0, -3)) * 180 / Math.PI;
      else if (hp.slice(-4) === "turn") H = parseFloat(hp.slice(0, -4)) * 360;
      else if (hp.slice(-4) === "grad") H = parseFloat(hp.slice(0, -4)) * 0.9;
      else H = parseFloat(hp);
    }
    if (!isFinite(L) || !isFinite(C) || !isFinite(H)) return "rgb(0, 0, 0)";
    var hrad = H * Math.PI / 180;
    var aa = C * Math.cos(hrad);
    var bb = C * Math.sin(hrad);
    var l_ = L + 0.3963377774 * aa + 0.2158037573 * bb;
    var m_ = L - 0.1055613458 * aa - 0.0638541728 * bb;
    var s_ = L - 0.0894841775 * aa - 1.2914855480 * bb;
    var l = l_ * l_ * l_;
    var m = m_ * m_ * m_;
    var ss = s_ * s_ * s_;
    var r = 4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * ss;
    var g = -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * ss;
    var b = -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * ss;
    function gamma(x) {
      x = clamp(x, 0, 1);
      return x <= 0.0031308 ? 12.92 * x : 1.055 * Math.pow(x, 1 / 2.4) - 0.055;
    }
    function hex2(v) {
      var h = Math.round(clamp(v, 0, 1) * 255).toString(16);
      return h.length < 2 ? "0" + h : h;
    }
    var R = hex2(gamma(r));
    var G = hex2(gamma(g));
    var B = hex2(gamma(b));
    if (alpha >= 0.999) return "#" + R + G + B;
    return "rgba(" + parseInt(R, 16) + ", " + parseInt(G, 16) + ", " + parseInt(B, 16) + ", " + round4(alpha) + ")";
  }

  var NAMED = {
    transparent: [0, 0, 0, 0],
    black: [0, 0, 0, 1],
    white: [255, 255, 255, 1],
    red: [255, 0, 0, 1],
    green: [0, 128, 0, 1],
    blue: [0, 0, 255, 1],
    yellow: [255, 255, 0, 1],
    orange: [255, 165, 0, 1],
    purple: [128, 0, 128, 1],
    gray: [128, 128, 128, 1],
    grey: [128, 128, 128, 1],
    currentcolor: [0, 0, 0, 1]
  };

  function CssColorTransformer(css) {
    this.css = css;
    this.defs = {};
    this.collectDefs();
  }

  CssColorTransformer.prototype.collectDefs = function () {
    var re = /(--[a-zA-Z0-9_-]+)\s*:\s*([^;{}]+)/g;
    var m;
    while ((m = re.exec(this.css))) {
      var k = m[1];
      var v = m[2].trim();
      if (v && !Object.prototype.hasOwnProperty.call(this.defs, k)) this.defs[k] = v;
    }
  };

  CssColorTransformer.prototype.resolveVars = function (text, depth) {
    depth = depth || 0;
    if (depth > 12) return text;
    var out = [];
    var i = 0;
    var n = text.length;
    while (i < n) {
      var j = text.indexOf("var(", i);
      if (j < 0) {
        out.push(text.slice(i));
        break;
      }
      out.push(text.slice(i, j));
      var end = findMatching(text, j + 3);
      if (end < 0) {
        out.push(text.slice(j));
        break;
      }
      var inner = text.slice(j + 4, end);
      var parts = splitTop(inner, ",");
      var name = parts[0].trim();
      var fallback = parts.length > 1 ? parts.slice(1).join(",").trim() : "";
      var val;
      if (name === "--lightningcss-light") val = fallback;
      else if (name === "--lightningcss-dark") val = "";
      else {
        val = Object.prototype.hasOwnProperty.call(this.defs, name) ? this.defs[name] : "";
        if (!val.trim() || val.trim() === "initial") val = fallback;
      }
      out.push(this.resolveVars(val, depth + 1));
      i = end + 1;
    }
    return out.join("");
  };

  CssColorTransformer.prototype.parseColor = function (raw, depth) {
    depth = depth || 0;
    if (depth > 10) return null;
    var s = this.resolveVars(String(raw).trim(), 0).trim();
    if (!s) return null;
    s = s.replace(/\/\*[\s\S]*?\*\//g, "").trim();
    if (!s) return null;
    var low = s.toLowerCase();
    if (Object.prototype.hasOwnProperty.call(NAMED, low)) return NAMED[low].slice();
    var m = /^#([0-9a-fA-F]{3,8})$/.exec(s);
    if (m) {
      var h = m[1];
      if (h.length === 3 || h.length === 4) h = h.replace(/./g, function (c) { return c + c; });
      if (h.length === 6) {
        return [parseInt(h.slice(0, 2), 16), parseInt(h.slice(2, 4), 16), parseInt(h.slice(4, 6), 16), 1];
      }
      if (h.length === 8) {
        return [parseInt(h.slice(0, 2), 16), parseInt(h.slice(2, 4), 16), parseInt(h.slice(4, 6), 16), parseInt(h.slice(6, 8), 16) / 255];
      }
      return null;
    }
    m = /^rgba?\(([\s\S]*)\)$/.exec(s);
    if (m) {
      var rawParts = m[1].replace(/\//g, " ").replace(/,/g, " ").split(/\s+/).filter(Boolean);
      if (rawParts.length >= 3) {
        function ch(p) {
          return p.slice(-1) === "%" ? parseFloat(p.slice(0, -1)) * 2.55 : parseFloat(p);
        }
        var r = Math.round(ch(rawParts[0]));
        var g = Math.round(ch(rawParts[1]));
        var b = Math.round(ch(rawParts[2]));
        var a = 1;
        if (rawParts.length >= 4) {
          var ap = rawParts[3];
          a = ap.slice(-1) === "%" ? parseFloat(ap.slice(0, -1)) / 100 : parseFloat(ap);
        }
        if (isFinite(r) && isFinite(g) && isFinite(b)) return [r, g, b, clamp(isFinite(a) ? a : 1, 0, 1)];
      }
      return null;
    }
    m = /^oklch\(([\s\S]*)\)$/.exec(s);
    if (m) return this.parseColor(oklchToRgba(m[1]), depth + 1);
    if (low.slice(0, 10) === "color-mix(" && s.slice(-1) === ")") {
      return this.evalColorMix(s.slice(10, -1), depth + 1);
    }
    return null;
  };

  CssColorTransformer.prototype.evalColorMix = function (inner, depth) {
    depth = depth || 0;
    var parts = splitTop(inner, ",");
    if (parts.length < 3) return null;
    var entries = [];
    for (var idx = 1; idx <= 2; idx++) {
      var p = parts[idx].trim();
      var pct = null;
      var pm = /([0-9]*\.?[0-9]+)%\s*$/.exec(p);
      if (pm) {
        pct = parseFloat(pm[1]) / 100;
        p = p.slice(0, pm.index).trim();
      }
      var col = this.parseColor(p, depth);
      if (!col) return null;
      entries.push([col, pct]);
    }
    var c1 = entries[0][0], p1 = entries[0][1];
    var c2 = entries[1][0], p2 = entries[1][1];
    if (p1 === null && p2 === null) { p1 = 0.5; p2 = 0.5; }
    else if (p1 === null) p1 = 1 - p2;
    else if (p2 === null) p2 = 1 - p1;
    var total = p1 + p2;
    if (!(total > 0)) return null;
    p1 /= total;
    p2 /= total;
    var a = p1 * c1[3] + p2 * c2[3];
    if (a <= 1e-9) return [0, 0, 0, 0];
    var r = (p1 * c1[0] * c1[3] + p2 * c2[0] * c2[3]) / a;
    var g = (p1 * c1[1] * c1[3] + p2 * c2[1] * c2[3]) / a;
    var b = (p1 * c1[2] * c1[3] + p2 * c2[2] * c2[3]) / a;
    return [Math.round(clamp(r, 0, 255)), Math.round(clamp(g, 0, 255)), Math.round(clamp(b, 0, 255)), clamp(a, 0, 1)];
  };

  CssColorTransformer.prototype.colorStr = function (c) {
    if (!c) return null;
    if (c[3] >= 0.999) {
      function hex(v) { var h = v.toString(16); return h.length < 2 ? "0" + h : h; }
      return "#" + hex(c[0]) + hex(c[1]) + hex(c[2]);
    }
    return "rgba(" + c[0] + ", " + c[1] + ", " + c[2] + ", " + round4(c[3]) + ")";
  };

  function findNextFunction(text, from) {
    var a = text.indexOf("oklch(", from);
    var b = text.indexOf("color-mix(", from);
    var j;
    var name;
    if (a < 0) { j = b; name = "color-mix"; }
    else if (b < 0) { j = a; name = "oklch"; }
    else if (a < b) { j = a; name = "oklch"; }
    else { j = b; name = "color-mix"; }
    while (j >= 0) {
      var prev = j > 0 ? text.charAt(j - 1) : "";
      if (!/[a-zA-Z0-9_-]/.test(prev)) return { index: j, name: name };
      var next = findNextFunction(text, j + 1);
      return next;
    }
    return null;
  }

  CssColorTransformer.prototype.transformFunctions = function (text, depth) {
    depth = depth || 0;
    if (depth > 15) return text;
    var out = [];
    var i = 0;
    var n = text.length;
    while (i < n) {
      var found = findNextFunction(text, i);
      if (!found) {
        out.push(text.slice(i));
        break;
      }
      var j = found.index;
      var name = found.name;
      var open = j + name.length;
      var end = findMatching(text, open);
      if (end < 0) {
        out.push(text.slice(i));
        break;
      }
      out.push(text.slice(i, j));
      var inner = text.slice(open + 1, end);
      if (name === "oklch") {
        out.push(oklchToRgba(inner));
      } else {
        var col = this.evalColorMix(inner, 0);
        var s = this.colorStr(col);
        out.push(s !== null ? s : text.slice(j, end + 1));
      }
      i = end + 1;
    }
    return out.join("");
  };

  CssColorTransformer.prototype.transform = function () {
    return this.transformFunctions(this.css);
  };

  function transformCss(css) {
    if (!css || (css.indexOf("@layer") < 0 && css.indexOf("oklch(") < 0 && css.indexOf("color-mix(") < 0)) return css;
    var flat = unwrapLayers(css);
    if (flat.indexOf("oklch(") < 0 && flat.indexOf("color-mix(") < 0) return flat;
    return new CssColorTransformer(flat).transform();
  }

  var api = { transformCss: transformCss, unwrapLayers: unwrapLayers };

  if (typeof module !== "undefined" && module.exports) module.exports = api;

  if (typeof document === "undefined" || typeof window === "undefined") return;
  if (root.__easynetCfCssCompat && root.__easynetCfCssCompat.scan) {
    root.__easynetCfCssCompat.scan();
    return;
  }

  function supportsModernCss() {
    if (typeof CSS === "undefined" || !CSS.supports) return false;
    try {
      if (!CSS.supports("color", "oklch(50% 0.1 20)")) return false;
      if (!CSS.supports("color", "color-mix(in srgb, red 50%, blue)")) return false;
      var style = document.createElement("style");
      style.textContent = "@layer __easynet_probe{.__easynet_probe_target{color:rgb(1,2,3)}}";
      var probe = document.createElement("div");
      probe.className = "__easynet_probe_target";
      (document.head || document.documentElement).appendChild(style);
      document.documentElement.appendChild(probe);
      var ok = false;
      try { ok = getComputedStyle(probe).color === "rgb(1, 2, 3)"; } catch (e) { ok = false; }
      if (probe.parentNode) probe.parentNode.removeChild(probe);
      if (style.parentNode) style.parentNode.removeChild(style);
      return ok;
    } catch (err) {
      return false;
    }
  }

  if (supportsModernCss()) {
    root.__easynetCfCssCompat = { supported: true, scan: function () {} };
    return;
  }

  var processedLinks = {};
  var processedStyles = typeof WeakSet !== "undefined" ? new WeakSet() : null;
  var pending = false;
  var observer = null;

  function isCloudflareUrl(url) {
    var host = (url.hostname || "").toLowerCase();
    return host === "cloudflare.com" || host.slice(-15) === ".cloudflare.com";
  }

  function injectCss(kind, key, css, media) {
    var style = document.createElement("style");
    style.setAttribute("data-easynet-cf-css", kind + ":" + key);
    if (media && media !== "all") style.media = media;
    style.textContent = css;
    (document.head || document.documentElement).appendChild(style);
  }

  function processLink(link) {
    if (!link || !link.href) return;
    var href = link.href;
    if (processedLinks[href]) return;
    processedLinks[href] = true;
    var url;
    try { url = new URL(href, location.href); } catch (e) { return; }
    if (url.protocol !== "https:" || !isCloudflareUrl(url)) return;
    if (url.hostname.toLowerCase() !== location.hostname.toLowerCase()) return;
    var media = link.media || "all";
    fetch(href, { credentials: "same-origin" }).then(function (res) {
      if (!res.ok) throw new Error("css " + res.status);
      return res.text();
    }).then(function (css) {
      var fixed = transformCss(css);
      if (!fixed) throw new Error("empty css");
      injectCss("link", href, fixed, media);
      try { link.disabled = true; } catch (e) {}
    }).catch(function (err) {
      // Leave the original stylesheet untouched if fetching/transforming fails.
      processedLinks[href] = false;
      if (root.__easynetCfCssCompat) root.__easynetCfCssCompat.lastError = String((err && err.stack) || err);
    });
  }

  function processInlineStyle(style) {
    if (!style) return;
    if (style.getAttribute && style.getAttribute("data-easynet-cf-css")) return;
    if (processedStyles) {
      if (processedStyles.has(style)) return;
      processedStyles.add(style);
    }
    var text = style.textContent || "";
    if (text.indexOf("@layer") < 0 && text.indexOf("oklch(") < 0 && text.indexOf("color-mix(") < 0) return;
    try { style.textContent = transformCss(text); } catch (e) {}
  }

  function scan() {
    pending = false;
    var links = document.querySelectorAll('link[rel~="stylesheet"]');
    for (var i = 0; i < links.length; i++) processLink(links[i]);
    var styles = document.querySelectorAll("style");
    for (var j = 0; j < styles.length; j++) processInlineStyle(styles[j]);
  }

  function scheduleScan() {
    if (pending) return;
    pending = true;
    if (typeof Promise !== "undefined") Promise.resolve().then(scan);
    else setTimeout(scan, 0);
  }

  root.__easynetCfCssCompat = {
    supported: false,
    scan: scheduleScan,
    transformCss: transformCss,
    lastError: ""
  };

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", scheduleScan);
  } else {
    scheduleScan();
  }
  if (typeof MutationObserver !== "undefined") {
    observer = new MutationObserver(function () { scheduleScan(); });
    observer.observe(document.documentElement || document, { childList: true, subtree: true });
  }
})(typeof globalThis !== "undefined" ? globalThis : this);
