export function loadReport() {
  return {
    month: 'November 2026',
    teams: [
      { name: 'Platform', closed: 42, opened: 30 },
      { name: 'Mobile', closed: 18, opened: 25 },
    ],
  };
}

export function percent(part, whole) {
  return whole === 0 ? 0 : Math.round((part / whole) * 100);
}

export function summarize(report) {
  const closed = report.teams.reduce((sum, team) => sum + team.closed, 0);
  const opened = report.teams.reduce((sum, team) => sum + team.opened, 0);
  return { closed, opened, ratio: percent(closed, closed + opened) };
}
