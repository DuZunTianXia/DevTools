async function fetchLiveVersions(envId, src) {
  const os = state.os || "windows";
  const arch = state.arch || "x86_64";
  const isWin = os === "windows";
  const isMac = os === "macos";
  const isArm = arch.includes("aarch64") || arch.includes("arm64");
  const isOfficial = src.kind === "official";
  const isProxy = src.kind === "proxy";
  const isMirror = src.kind === "mirror";
  const baseClean = trimSlash(src.url);
  const preset = src.preset || "custom";

  // Helper for Apache mirrors (Spark / Hadoop / HBase)
  const apacheBaseFor = (subPath) => {
    if (isOfficial || isProxy) return "https://downloads.apache.org/" + subPath;
    if (preset === "huaweicloud") return "https://mirrors.huaweicloud.com/apache/" + subPath;
    if (preset === "aliyun") return "https://mirrors.aliyun.com/apache/" + subPath;
    if (preset === "tencent") return "https://mirrors.cloud.tencent.com/apache/" + subPath;
    if (preset === "npmmirror") return "https://mirrors.aliyun.com/apache/" + subPath;
    return baseClean + "/apache/" + subPath;
  };

  if (envId === "nodejs") {
    let base = "https://nodejs.org/dist";
    let provider = src.name;
    if (isMirror) {
      if (preset === "huaweicloud") base = "https://mirrors.huaweicloud.com/nodejs";
      else if (preset === "tencent") base = "https://mirrors.cloud.tencent.com/nodejs-release";
      else if (preset === "npmmirror" || preset === "aliyun") base = "https://registry.npmmirror.com/-/binary/node";
      else base = baseClean + "/nodejs";
    }
    let list;
    try {
      list = await fetchRemoteJson(base + "/index.json");
    } catch (err) {
      if (isMirror && preset === "custom") {
        base = "https://nodejs.org/dist";
        provider = src.name + " (回退官方索引)";
        list = await fetchRemoteJson(base + "/index.json");
      } else {
        throw err;
      }
    }
    const seenMajor = new Map();
    const picked = [];
    for (const item of list) {
      const ver = String(item.version || "").replace(/^v/, "");
      const major = ver.split(".")[0];
      const count = seenMajor.get(major) || 0;
      if (count >= 3) continue;
      seenMajor.set(major, count + 1);
      const suffix = isWin
        ? (isArm ? "win-arm64.zip" : "win-x64.zip")
        : isMac
        ? (isArm ? "darwin-arm64.tar.gz" : "darwin-x64.tar.gz")
        : (isArm ? "linux-arm64.tar.xz" : "linux-x64.tar.xz");
      const fileName = "node-v" + ver + "-" + suffix;
      const rawUrl = base + "/v" + ver + "/" + fileName;
      picked.push({
        version: ver,
        tag: item.lts ? ("LTS · " + item.lts) : (Number(major) % 2 === 1 ? "Current" : "Release"),
        note: (item.date || "") + " · " + fileName,
        url: isProxy ? applySourceProxy(rawUrl, src) : rawUrl,
        fileName,
      });
      if (picked.length >= 18) break;
    }
    return { provider, items: picked };
  }

  if (envId === "java") {
    const avail = await fetchRemoteJson("https://api.adoptium.net/v3/info/available_releases");
    const ltsSet = new Set(avail.available_lts_releases || [21, 17, 11, 8]);
    const majors = Array.from(new Set([
      ...(avail.available_lts_releases || []).slice(-4).reverse(),
      avail.most_recent_feature_release,
    ].filter(Boolean))).sort((a, b) => b - a).slice(0, 5);
    const adOs = isWin ? "windows" : isMac ? "mac" : "linux";
    const adArch = isArm ? "aarch64" : "x64";
    const results = await Promise.all(
      majors.map((maj) =>
        fetchRemoteJson(
          "https://api.adoptium.net/v3/assets/feature_releases/" + maj +
          "/ga?architecture=" + adArch + "&heap_size=normal&image_type=jdk&jvm_impl=hotspot&os=" + adOs + "&page_size=2&vendor=eclipse"
        ).catch(() => [])
      )
    );
    const items = [];
    for (let i = 0; i < majors.length; i++) {
      const maj = majors[i];
      const releases = Array.isArray(results[i]) ? results[i] : [];
      for (const rel of releases) {
        const pkg = rel.binaries?.[0]?.package;
        if (!pkg?.link) continue;
        const rawVer = rel.version_data?.openjdk_version || rel.release_name || String(maj);
        const ver = String(rawVer).replace(/^jdk-?/i, "").replace(/-LTS$/i, "");
        items.push({
          version: ver,
          tag: ltsSet.has(maj) ? ("JDK " + maj + " LTS") : ("JDK " + maj),
          note: [fmtSize(pkg.size), pkg.name].filter(Boolean).join(" · "),
          url: applySourceProxy(pkg.link, src),
          fileName: pkg.name || ("temurin-" + ver + (isWin ? ".zip" : ".tar.gz")),
          sizeBytes: Number(pkg.size) || 0,
        });
      }
    }
    return {
      provider: isOfficial ? "官方源 (Eclipse Adoptium)" : (src.name + " · Adoptium Temurin"),
      items,
    };
  }

  if (envId === "python") {
    if (isMirror && (preset === "npmmirror" || preset === "aliyun")) {
      const rows = await fetchRemoteJson("https://registry.npmmirror.com/-/binary/python/");
      const vers = rows
        .filter((r) => r.type === "dir" && /^\d+\.\d+\.\d+\/$/.test(r.name))
        .map((r) => r.name.replace(/\/$/, ""))
        .filter((v) => Number(v.split(".")[0]) === 3 && Number(v.split(".")[1]) >= 9)
        .sort(compareSemverDesc);
      const seenMinor = new Map();
      const items = [];
      for (const v of vers) {
        const minor = v.split(".").slice(0, 2).join(".");
        const cnt = seenMinor.get(minor) || 0;
        if (cnt >= 3) continue;
        seenMinor.set(minor, cnt + 1);
        const fileName = isWin
          ? ("python-" + v + (isArm ? "-embed-arm64.zip" : "-embed-amd64.zip"))
          : ("Python-" + v + ".tgz");
        items.push({
          version: v,
          tag: "Python " + minor,
          note: fileName + (isWin ? " (便携免安装)" : " (源码包)"),
          url: "https://registry.npmmirror.com/-/binary/python/" + v + "/" + fileName,
          fileName,
        });
        if (items.length >= 16) break;
      }
      return { provider: src.name + " (Python 镜像)", items };
    }
    if (isMirror && (preset === "huaweicloud" || preset === "custom")) {
      const pyBase = preset === "huaweicloud" ? "https://mirrors.huaweicloud.com/python" : (baseClean + "/python");
      try {
        const html = await fetchRemoteText(pyBase + "/");
        const vers = parseHtmlDirLinks(html, /href="(3\.\d+\.\d+)\/"/).sort(compareSemverDesc);
        const seenMinor = new Map();
        const items = [];
        for (const v of vers) {
          const minor = v.split(".").slice(0, 2).join(".");
          const cnt = seenMinor.get(minor) || 0;
          if (cnt >= 3) continue;
          seenMinor.set(minor, cnt + 1);
          const fileName = isWin
            ? ("python-" + v + (isArm ? "-embed-arm64.zip" : "-embed-amd64.zip"))
            : ("Python-" + v + ".tgz");
          items.push({
            version: v,
            tag: "Python " + minor,
            note: fileName,
            url: pyBase + "/" + v + "/" + fileName,
            fileName,
          });
          if (items.length >= 16) break;
        }
        if (items.length) return { provider: src.name, items };
      } catch (_) {}
    }
    const eol = await fetchRemoteJson("https://endoflife.date/api/python.json");
    const items = eol
      .filter((r) => r.latest && /^3\./.test(r.latest))
      .slice(0, 12)
      .map((r) => {
        const v = r.latest;
        const fileName = isWin
          ? ("python-" + v + (isArm ? "-embed-arm64.zip" : "-embed-amd64.zip"))
          : ("Python-" + v + ".tgz");
        const rawUrl = "https://www.python.org/ftp/python/" + v + "/" + fileName;
        return {
          version: v,
          tag: r.eol === false || String(r.eol) > "2027" ? "推荐" : "维护版",
          note: (r.latestReleaseDate || "") + " · " + fileName,
          url: isProxy ? applySourceProxy(rawUrl, src) : rawUrl,
          fileName,
        };
      });
    return { provider: isOfficial ? "Python.org 官方源" : (src.name + " (Python 官方索引)"), items };
  }

  if (envId === "dotnet") {
    const idx = await fetchRemoteJson("https://dotnetcli.blob.core.windows.net/dotnet/release-metadata/releases-index.json");
    const rid = isWin ? (isArm ? "win-arm64" : "win-x64") : isMac ? (isArm ? "osx-arm64" : "osx-x64") : (isArm ? "linux-arm64" : "linux-x64");
    const ext = isWin ? "zip" : "tar.gz";
    const channels = (idx["releases-index"] || []).filter((c) => c["latest-sdk"]).slice(0, 8);
    const items = channels.map((c) => {
      const sdk = c["latest-sdk"];
      const fileName = "dotnet-sdk-" + sdk + "-" + rid + "." + ext;
      const rawUrl = "https://builds.dotnet.microsoft.com/dotnet/Sdk/" + sdk + "/" + fileName;
      return {
        version: sdk,
        tag: String(c["release-type"] || "STS").toUpperCase(),
        note: ".NET " + c["channel-version"] + " · " + (c["latest-release-date"] || "") + " · " + fileName,
        url: isProxy ? applySourceProxy(rawUrl, src) : rawUrl,
        fileName,
      };
    });
    return { provider: isOfficial ? "Microsoft .NET 官方 CDN" : (src.name + " · Microsoft CDN"), items };
  }

  if (envId === "go") {
    const useCn = isMirror;
    const host = useCn ? "https://golang.google.cn" : "https://go.dev";
    const list = await fetchRemoteJson(host + "/dl/?mode=json&include=all");
    const targetOs = isWin ? "windows" : isMac ? "darwin" : "linux";
    const targetArch = isArm ? "arm64" : "amd64";
    const items = [];
    for (const rel of list) {
      if (!rel.stable) continue;
      const ver = String(rel.version || "").replace(/^go/, "");
      const file = (rel.files || []).find((f) => f.os === targetOs && f.arch === targetArch && f.kind === "archive");
      if (!file) continue;
      const rawUrl = host + "/dl/" + file.filename;
      items.push({
        version: ver,
        tag: items.length === 0 ? "Latest" : "Stable",
        note: [fmtSize(file.size), file.filename].filter(Boolean).join(" · "),
        url: isProxy ? applySourceProxy(rawUrl, src) : rawUrl,
        fileName: file.filename,
        sizeBytes: Number(file.size) || 0,
      });
      if (items.length >= 16) break;
    }
    return { provider: useCn ? (src.name + " · golang.google.cn") : (isOfficial ? "Go 官方源 (go.dev)" : src.name), items };
  }

  if (envId === "rust") {
    const rels = await fetchRemoteJson("https://api.github.com/repos/rust-lang/rust/releases?per_page=15");
    const triple = isWin
      ? (isArm ? "aarch64-pc-windows-msvc" : "x86_64-pc-windows-msvc")
      : isMac
      ? (isArm ? "aarch64-apple-darwin" : "x86_64-apple-darwin")
      : (isArm ? "aarch64-unknown-linux-gnu" : "x86_64-unknown-linux-gnu");
    const base = isMirror ? "https://rsproxy.cn/dist" : "https://static.rust-lang.org/dist";
    const items = (rels || [])
      .filter((r) => !r.prerelease && /^\d+\.\d+\.\d+$/.test(r.tag_name || ""))
      .map((r, i) => {
        const ver = r.tag_name;
        const fileName = "rust-" + ver + "-" + triple + ".tar.gz";
        const rawUrl = base + "/" + fileName;
        return {
          version: ver,
          tag: i === 0 ? "Latest" : "Stable",
          note: (r.published_at || "").slice(0, 10) + " · " + fileName,
          url: isProxy ? applySourceProxy(rawUrl, src) : rawUrl,
          fileName,
        };
      });
    return { provider: isMirror ? (src.name + " · rsproxy.cn") : (isOfficial ? "Rust 官方 Dist" : src.name), items };
  }

  if (envId === "flutter") {
    const useCn = isMirror;
    const baseHost = useCn ? "https://storage.flutter-io.cn" : "https://storage.googleapis.com";
    const plat = isWin ? "windows" : isMac ? "macos" : "linux";
    const data = await fetchRemoteJson(baseHost + "/flutter_infra_release/releases/releases_" + plat + ".json");
    const baseUrl = useCn
      ? "https://storage.flutter-io.cn/flutter_infra_release/releases"
      : (data.base_url || "https://storage.googleapis.com/flutter_infra_release/releases");
    const stables = (data.releases || []).filter((r) => r.channel === "stable").slice(0, 16);
    const items = stables.map((r, i) => {
      const rawUrl = baseUrl + "/" + r.archive;
      const fileName = r.archive.split("/").pop() || ("flutter-" + r.version + ".zip");
      return {
        version: r.version,
        tag: i === 0 ? "Latest Stable" : "Stable",
        note: (r.release_date || "").slice(0, 10) + " · Dart " + (r.dart_sdk_version || "-"),
        url: isProxy ? applySourceProxy(rawUrl, src) : rawUrl,
        fileName,
      };
    });
    return { provider: useCn ? (src.name + " · flutter-io.cn") : (isOfficial ? "Google Flutter 官方源" : src.name), items };
  }

  if (envId === "git") {
    const rels = await fetchRemoteJson("https://api.github.com/repos/git-for-windows/git/releases?per_page=15");
    const items = [];
    for (const r of rels || []) {
      if (r.prerelease) continue;
      const assets = r.assets || [];
      const asset =
        assets.find((a) => /^MinGit-.*-64-bit\.zip$/i.test(a.name) && !a.name.includes("busybox")) ||
        assets.find((a) => /^PortableGit-.*-64-bit\.7z\.exe$/i.test(a.name)) ||
        assets.find((a) => /^Git-.*-64-bit\.exe$/i.test(a.name));
      if (!asset) continue;
      const ver = String(r.tag_name || "").replace(/^v/, "").replace(/\.windows\.\d+$/, "");
      const url = isMirror
        ? "https://registry.npmmirror.com/-/binary/git-for-windows/" + encodeURIComponent(r.tag_name) + "/" + encodeURIComponent(asset.name)
        : applySourceProxy(asset.browser_download_url, src);
      items.push({
        version: ver,
        tag: items.length === 0 ? "Latest" : "Stable",
        note: [fmtSize(asset.size), asset.name].filter(Boolean).join(" · "),
        url,
        fileName: asset.name,
        sizeBytes: Number(asset.size) || 0,
      });
      if (items.length >= 12) break;
    }
    return { provider: isMirror ? (src.name + " · npmmirror") : (isOfficial ? "Git for Windows 官方" : src.name), items };
  }

  if (envId === "docker") {
    const sub = isWin ? "win/static/stable/x86_64/" : isMac ? "mac/static/stable/x86_64/" : "linux/static/stable/x86_64/";
    let base = "https://download.docker.com/" + sub;
    let provider = src.name;
    if (isMirror) {
      if (preset === "huaweicloud") base = "https://mirrors.huaweicloud.com/docker-ce/" + sub;
      else if (preset === "tencent") base = "https://mirrors.cloud.tencent.com/docker-ce/" + sub;
      else if (preset === "aliyun" || preset === "npmmirror") base = "https://mirrors.aliyun.com/docker-ce/" + sub;
      else base = baseClean + "/docker-ce/" + sub;
    }
    let html;
    try {
      html = await fetchRemoteText(base);
    } catch (err) {
      if (isMirror && preset === "custom") {
        base = "https://download.docker.com/" + sub;
        provider = src.name + " (回退官方)";
        html = await fetchRemoteText(base);
      } else {
        throw err;
      }
    }
    const files = parseHtmlDirLinks(html, /href="(docker-(\d+\.\d+\.\d+)\.(?:zip|tgz))"/);
    const items = files
      .map((fileName) => {
        const m = fileName.match(/docker-(\d+\.\d+\.\d+)/);
        return { fileName, version: m ? m[1] : fileName };
      })
      .sort((a, b) => compareSemverDesc(a.version, b.version))
      .slice(0, 16)
      .map((it, i) => ({
        version: it.version,
        tag: i === 0 ? "Latest" : "Static",
        note: it.fileName + " (静态二进制包)",
        url: isProxy ? applySourceProxy(base + it.fileName, src) : (base + it.fileName),
        fileName: it.fileName,
      }));
    return { provider, items };
  }

  if (envId === "php") {
    const data = await fetchRemoteJson("https://windows.php.net/downloads/releases/releases.json");
    const items = [];
    for (const [branch, info] of Object.entries(data || {})) {
      if (!info || !info.version) continue;
      const buildKey = Object.keys(info).find((k) => /^nts-vs\d+-x64$/i.test(k)) ||
        Object.keys(info).find((k) => /^ts-vs\d+-x64$/i.test(k));
      const zip = buildKey ? info[buildKey]?.zip : null;
      if (!zip?.path) continue;
      const rawUrl = "https://windows.php.net/downloads/releases/" + zip.path;
      items.push({
        version: info.version,
        tag: "PHP " + branch,
        note: [zip.size, zip.path].filter(Boolean).join(" · "),
        url: isProxy ? applySourceProxy(rawUrl, src) : rawUrl,
        fileName: zip.path,
      });
    }
    items.sort((a, b) => compareSemverDesc(a.version, b.version));
    return { provider: isOfficial ? "PHP.net 官方发行库" : (src.name + " · PHP.net"), items };
  }

  if (envId === "spark") {
    let base = apacheBaseFor("spark/");
    let provider = src.name;
    let html;
    try {
      html = await fetchRemoteText(base);
    } catch (err) {
      if (isMirror && preset === "custom") {
        base = "https://downloads.apache.org/spark/";
        provider = src.name + " (回退官方)";
        html = await fetchRemoteText(base);
      } else {
        throw err;
      }
    }
    const vers = parseHtmlDirLinks(html, /href="spark-(\d+\.\d+\.\d+)\/"/).sort(compareSemverDesc).slice(0, 10);
    const items = vers.map((v, i) => {
      const fileName = "spark-" + v + "-bin-hadoop3.tgz";
      const rawUrl = base + "spark-" + v + "/" + fileName;
      return {
        version: v,
        tag: i === 0 ? "Latest" : "Hadoop3",
        note: fileName,
        url: isProxy ? applySourceProxy(rawUrl, src) : rawUrl,
        fileName,
      };
    });
    return { provider, items };
  }

  if (envId === "hadoop") {
    let base = apacheBaseFor("hadoop/common/");
    let provider = src.name;
    let html;
    try {
      html = await fetchRemoteText(base);
    } catch (err) {
      if (isMirror && preset === "custom") {
        base = "https://downloads.apache.org/hadoop/common/";
        provider = src.name + " (回退官方)";
        html = await fetchRemoteText(base);
      } else {
        throw err;
      }
    }
    const vers = parseHtmlDirLinks(html, /href="hadoop-(\d+\.\d+\.\d+)\/"/).sort(compareSemverDesc).slice(0, 10);
    const items = vers.map((v, i) => {
      const fileName = "hadoop-" + v + ".tar.gz";
      const rawUrl = base + "hadoop-" + v + "/" + fileName;
      return {
        version: v,
        tag: i === 0 ? "Latest" : "Stable",
        note: fileName,
        url: isProxy ? applySourceProxy(rawUrl, src) : rawUrl,
        fileName,
      };
    });
    return { provider, items };
  }

  if (envId === "hbase") {
    let base = apacheBaseFor("hbase/");
    let provider = src.name;
    let html;
    try {
      html = await fetchRemoteText(base);
    } catch (err) {
      if (isMirror && preset === "custom") {
        base = "https://downloads.apache.org/hbase/";
        provider = src.name + " (回退官方)";
        html = await fetchRemoteText(base);
      } else {
        throw err;
      }
    }
    const vers = parseHtmlDirLinks(html, /href="(\d+\.\d+\.\d+)\/"/).sort(compareSemverDesc).slice(0, 10);
    const items = vers.map((v, i) => {
      const fileName = "hbase-" + v + "-bin.tar.gz";
      const rawUrl = base + v + "/" + fileName;
      return {
        version: v,
        tag: i === 0 ? "Latest" : "Stable",
        note: fileName,
        url: isProxy ? applySourceProxy(rawUrl, src) : rawUrl,
        fileName,
      };
    });
    return { provider, items };
  }

  if (envId === "mysql") {
    if (isMirror) {
      const base = preset === "custom" ? (baseClean + "/mysql/Downloads/") : "https://mirrors.huaweicloud.com/mysql/Downloads/";
      try {
        const rootHtml = await fetchRemoteText(base);
        const branches = parseHtmlDirLinks(rootHtml, /href="(MySQL-\d+\.\d+)\/"/)
          .sort((a, b) => compareSemverDesc(a.replace("MySQL-", ""), b.replace("MySQL-", "")))
          .slice(0, 3);
        const items = [];
        for (const br of branches) {
          const subHtml = await fetchRemoteText(base + br + "/").catch(() => "");
          const pat = isWin
            ? /href="(mysql-\d+\.\d+\.\d+-winx64\.zip)"/
            : /href="(mysql-\d+\.\d+\.\d+-(?:linux|macos)[^"]*\.tar\.(?:gz|xz))"/;
          const files = parseHtmlDirLinks(subHtml, pat)
            .sort((a, b) => compareSemverDesc(a, b))
            .slice(0, 4);
          for (const f of files) {
            const m = f.match(/mysql-(\d+\.\d+\.\d+)/);
            items.push({
              version: m ? m[1] : f,
              tag: br.replace("MySQL-", "") === "8.4" ? "LTS" : br,
              note: f,
              url: base + br + "/" + f,
              fileName: f,
            });
          }
        }
        if (items.length) {
          return { provider: preset === "huaweicloud" || preset === "custom" ? src.name : (src.name + " · 华为云 MySQL"), items };
        }
      } catch (_) {}
    }
    const eol = await fetchRemoteJson("https://endoflife.date/api/mysql.json");
    const items = eol
      .filter((r) => r.latest)
      .slice(0, 8)
      .map((r) => {
        const fileName = "mysql-" + r.latest + "-winx64.zip";
        const rawUrl = "https://dev.mysql.com/get/Downloads/MySQL-" + r.cycle + "/" + fileName;
        return {
          version: r.latest,
          tag: r.lts ? "LTS" : ("MySQL " + r.cycle),
          note: (r.latestReleaseDate || "") + " · " + fileName,
          url: isProxy ? applySourceProxy(rawUrl, src) : rawUrl,
          fileName,
        };
      });
    return { provider: isOfficial ? "MySQL 官方源 (dev.mysql.com)" : (src.name + " · MySQL 官方"), items };
  }

  if (envId === "pgsql") {
    const eol = await fetchRemoteJson("https://endoflife.date/api/postgresql.json");
    const items = eol
      .filter((r) => r.latest)
      .slice(0, 10)
      .map((r, i) => {
        const fileName = "postgresql-" + r.latest + "-1-windows-x64-binaries.zip";
        const rawUrl = "https://get.enterprisedb.com/postgresql/" + fileName;
        return {
          version: r.latest,
          tag: i === 0 ? "Latest" : ("PG " + r.cycle),
          note: (r.latestReleaseDate || "") + " · " + fileName,
          url: isProxy ? applySourceProxy(rawUrl, src) : rawUrl,
          fileName,
        };
      });
    return { provider: isOfficial ? "EnterpriseDB PostgreSQL 官方源" : (src.name + " · EnterpriseDB"), items };
  }

  if (envId === "mongodb") {
    const data = await fetchRemoteJson("https://downloads.mongodb.org/current.json");
    const items = [];
    const seen = new Set();
    for (const v of data.versions || []) {
      if (v.release_candidate || !v.version || seen.has(v.version)) continue;
      const dl = (v.downloads || []).find((d) => {
        if (!d.archive?.url) return false;
        const ed = String(d.edition || "").toLowerCase();
        if (ed === "enterprise" || ed === "source") return false;
        const target = String(d.target || "").toLowerCase();
        const urlLower = String(d.archive.url || "").toLowerCase();
        if (isWin) {
          return (
            (ed === "base" || ed === "targeted" || !ed) &&
            d.arch === "x86_64" &&
            (target.includes("win") || urlLower.includes("/windows/")) &&
            urlLower.endsWith(".zip")
          );
        }
        if (isMac) {
          const wantArch = isArm ? "arm64" : "x86_64";
          return (
            (ed === "base" || ed === "targeted" || !ed) &&
            d.arch === wantArch &&
            (target.includes("mac") || target.includes("osx") || urlLower.includes("/osx/"))
          );
        }
        const wantArch = isArm ? "aarch64" : "x86_64";
        return (
          (ed === "targeted" || ed === "base" || !ed) &&
          d.arch === wantArch &&
          (urlLower.includes("/linux/") || target.includes("ubuntu") || target.includes("debian"))
        );
      });
      if (!dl) continue;
      seen.add(v.version);
      const rawUrl = dl.archive.url;
      const fileName = rawUrl.split("/").pop() || ("mongodb-" + v.version + (isWin ? ".zip" : ".tgz"));
      const majorMinor = String(v.version).split(".").slice(0, 2).join(".");
      items.push({
        version: v.version,
        tag: items.length === 0 ? "Latest" : ("MongoDB " + majorMinor),
        note: [v.date, fmtSize(dl.archive?.size), fileName].filter(Boolean).join(" · "),
        url: isProxy ? applySourceProxy(rawUrl, src) : rawUrl,
        fileName,
        sizeBytes: Number(dl.archive?.size) || 0,
      });
      if (items.length >= 14) break;
    }
    return { provider: isOfficial ? "MongoDB 官方发行库 (fastdl.mongodb.org)" : (src.name + " · MongoDB 官方 CDN"), items };
  }

  if (envId === "redis") {
    const repo = isWin ? "redis-windows/redis-windows" : "redis/redis";
    const rels = await fetchRemoteJson("https://api.github.com/repos/" + repo + "/releases?per_page=14");
    const items = [];
    for (const r of rels || []) {
      if (r.prerelease) continue;
      const assets = r.assets || [];
      const asset = isWin
        ? (assets.find((a) => /msys2\.zip$/i.test(a.name)) || assets.find((a) => /\.zip$/i.test(a.name)))
        : assets.find((a) => /\.tar\.gz$/i.test(a.name));
      const rawUrl = asset?.browser_download_url || r.tarball_url;
      if (!rawUrl) continue;
      const fileName = asset?.name || ("redis-" + r.tag_name + ".tar.gz");
      items.push({
        version: String(r.tag_name || "").replace(/^v/, ""),
        tag: items.length === 0 ? "Latest" : "Stable",
        note: [fmtSize(asset?.size), fileName].filter(Boolean).join(" · "),
        url: applySourceProxy(rawUrl, src),
        fileName,
        sizeBytes: Number(asset?.size) || 0,
      });
      if (items.length >= 12) break;
    }
    return { provider: isOfficial ? ("GitHub " + repo) : (src.name + " · " + repo), items };
  }

  if (envId === "rabbitmq") {
    const rels = await fetchRemoteJson("https://api.github.com/repos/rabbitmq/rabbitmq-server/releases?per_page=14");
    const items = [];
    for (const r of rels || []) {
      if (r.prerelease) continue;
      const assets = r.assets || [];
      const asset = isWin
        ? assets.find((a) => /rabbitmq-server-windows-.*\.zip$/i.test(a.name))
        : assets.find((a) => /rabbitmq-server-generic-unix-.*\.tar\.xz$/i.test(a.name));
      if (!asset) continue;
      items.push({
        version: String(r.tag_name || "").replace(/^v/, ""),
        tag: items.length === 0 ? "Latest" : "Stable",
        note: [fmtSize(asset.size), asset.name].filter(Boolean).join(" · "),
        url: applySourceProxy(asset.browser_download_url, src),
        fileName: asset.name,
        sizeBytes: Number(asset.size) || 0,
      });
      if (items.length >= 12) break;
    }
    return { provider: isOfficial ? "RabbitMQ 官方 GitHub" : (src.name + " · RabbitMQ"), items };
  }

  if (envId === "minio") {
    const rels = await fetchRemoteJson("https://api.github.com/repos/minio/minio/releases?per_page=15");
    const plat = isWin ? "windows" : isMac ? "darwin" : "linux";
    const mArch = isArm ? "arm64" : "amd64";
    const items = (rels || [])
      .filter((r) => String(r.tag_name || "").startsWith("RELEASE."))
      .slice(0, 12)
      .map((r, i) => {
        const tag = r.tag_name;
        const fileName = isWin ? "minio.exe" : "minio";
        const rawUrl = "https://dl.min.io/server/minio/release/" + plat + "-" + mArch + "/archive/minio." + tag + (isWin ? ".exe" : "");
        return {
          version: tag,
          tag: i === 0 ? "Latest" : "Release",
          note: (r.published_at || "").slice(0, 10) + " · " + plat + "-" + mArch + " 单文件二进制",
          url: isProxy ? applySourceProxy(rawUrl, src) : rawUrl,
          fileName,
        };
      });
    return { provider: isOfficial ? "MinIO 官方发行库" : (src.name + " · dl.min.io"), items };
  }

  return { provider: src.name, items: [] };
}
