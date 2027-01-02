export function normalizeFilterQuery(query) {
  return String(query ?? "").trim().toLowerCase();
}

export function filterFindings(findings, query, categoryLabels = {}) {
  const needle = normalizeFilterQuery(query);
  if (!needle) return findings;

  return findings.filter((finding) => {
    const path = String(finding.entry?.path ?? "").toLowerCase();
    if (path.includes(needle)) return true;

    const categoryKey = String(finding.category ?? "").toLowerCase();
    const categoryLabel = String(
      categoryLabels[finding.category] ?? finding.category ?? ""
    ).toLowerCase();
    if (categoryKey.includes(needle) || categoryLabel.includes(needle)) {
      return true;
    }

    const verdict = String(finding.verdict ?? "").toLowerCase();
    if (verdict.includes(needle)) return true;

    const reasons = Array.isArray(finding.reasons)
      ? finding.reasons.join(" ").toLowerCase()
      : "";
    return reasons.includes(needle);
  });
}

export function filterDuplicateSets(sets, query) {
  const needle = normalizeFilterQuery(query);
  if (!needle) return sets;

  return sets.filter((set) => {
    if (String(set.hash ?? "").toLowerCase().includes(needle)) return true;
    return (set.paths ?? []).some((p) =>
      String(p ?? "").toLowerCase().includes(needle)
    );
  });
}
