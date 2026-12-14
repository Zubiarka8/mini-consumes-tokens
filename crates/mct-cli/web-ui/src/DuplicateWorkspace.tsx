import { useMemo, useRef, useState } from "react";
import { Copy, CopyCheck, Eye, EyeOff, ExternalLink, X } from "lucide-react";
import { CodeView, revealLine, type LineMark } from "./code/CodeView";
import { History } from "./History";
import { ReviewPanel } from "./ReviewPanel";
import { BackButton, PaneBody, Swatch, Workspace } from "./Workspace";
import { useSource } from "./hooks";
import { cn } from "./lib/cn";
import { copyText } from "./notify";
import { ActionGroup, Caution, LoadState } from "./ui/actions";
import { Badge, stateTone } from "./ui/badge";
import { Button } from "./ui/button";
import { Section } from "./ui/section";
import type {
  Bridge,
  Difference,
  DuplicateFinding,
  Member,
  Review,
  WorkspaceProps,
} from "./types";

/** Lines shown above and below each fragment, so the duplicate is seen in its place. */
export const CONTEXT = 5;

/** The name of a file within its group: A, B … Z, AA, AB … (spreadsheet columns), so it can be told apart and named. */
export function fileLetter(index: number): string {
  let letters = "";
  for (let rest = index + 1; rest > 0; rest = Math.floor((rest - 1) / 26))
    letters = String.fromCharCode(65 + ((rest - 1) % 26)) + letters;
  return letters;
}

/** The file's letter as a chip, the same in the list, the column and the review. */
function Letter({
  index,
  bridge,
  dim,
}: {
  index: number;
  bridge: Bridge;
  dim?: boolean;
}) {
  const letter = fileLetter(index);
  return (
    <span
      role="img"
      aria-label={bridge.t("dup.fileLetter", { letter })}
      className={cn(
        "inline-flex h-[18px] min-w-[22px] shrink-0 items-center justify-center rounded-sm px-1 font-mono text-[11px] font-bold",
        dim ? "bg-elevated text-fg-2" : "bg-primary text-on-primary",
      )}
    >
      {letter}
    </span>
  );
}

const basename = (path: string) => path.split("/").pop() ?? path;
const range = (member: Member) => `${member.start}–${member.end}`;

/**
 * What tells each file of a group apart: the folders between the path start
 * and end every member shares. `crates/mct-lang-bash/tests/duplicates.rs` and
 * `crates/mct-lang-cpp/tests/duplicates.rs` read `mct-lang-bash` and
 * `mct-lang-cpp`. Members in one file fall back to the file name.
 */
export function distinctLabels(paths: string[]): string[] {
  const parts = paths.map((path) => path.split("/"));
  const shortest = Math.min(...parts.map((p) => p.length));
  const same = (pick: (p: string[]) => string) =>
    parts.every((p) => pick(p) === pick(parts[0]));
  let head = 0;
  while (head < shortest - 1 && same((p) => p[head])) head += 1;
  let tail = 0;
  while (tail < shortest - head && same((p) => p[p.length - 1 - tail]))
    tail += 1;
  return parts.map((p) => {
    const middle = p.slice(head, p.length - tail);
    return middle.length ? middle.join("/") : (p[p.length - 1] ?? "");
  });
}

/**
 * Lines the detector found different, per member, with the differing values
 * to box. Values and lines are in member order; two differences on one line
 * share its mark.
 */
function differenceMarks(
  members: number,
  evidence: DuplicateFinding["evidence"],
  bridge: Bridge,
): Map<number, LineMark>[] {
  const { t } = bridge;
  return Array.from({ length: members }, (_, member) => {
    const marks = new Map<number, LineMark>();
    for (const difference of evidence?.differences ?? []) {
      const line = difference.lines[member];
      if (!line) continue;
      const value = difference.values[member] ?? "";
      const text = `${t(`rw.kind.${difference.kind}`)}: ${value}`;
      const known = marks.get(line);
      marks.set(line, {
        glyph: "≠",
        label: t("rw.diffMark"),
        title: known?.title ? `${known.title}\n${text}` : text,
        words: [...(known?.words ?? []), value],
      });
    }
    return marks;
  });
}

/** One file of the duplicate: its path and lines, then its fragment among its context lines. */
function FileColumn({
  item,
  index,
  label,
  selected,
  marks,
  props,
  onHide,
}: {
  item: DuplicateFinding;
  index: number;
  /** What tells this file apart from the others of the group. */
  label: string;
  selected: boolean;
  marks: Map<number, LineMark>;
  props: WorkspaceProps;
  onHide?(): void;
}) {
  const { bridge, onSelectFile } = props;
  const { t } = bridge;
  const member = item.members[index];
  const start = Math.max(1, member.start - CONTEXT);
  const fetched = useSource(
    bridge,
    { path: member.path, start, end: member.end + CONTEXT },
    `review-member-${index}`,
    // The finding's own lines change when the file is edited and the finding
    // is refreshed; a save that only changes the review leaves them as they were.
    member.code?.join("\n"),
  )!;
  // Until its context arrives, the fragment the finding carries is shown.
  const loaded =
    fetched.status !== "ready" && member.code
      ? {
          status: "ready" as const,
          data: { start: member.start, lines: member.code },
        }
      : fetched;
  // Stable, so CodeView's memo holds when only the selected file changes.
  const block = useMemo(
    () => ({ from: member.start, to: member.end }),
    [member.start, member.end],
  );
  const own = (lines: string[], first: number) =>
    lines.slice(member.start - first, member.end - first + 1);
  return (
    <section
      aria-label={`${member.path}:${range(member)}`}
      data-member={index}
      className={cn(
        "flex min-w-[280px] flex-1 flex-col border-r border-line bg-code last:border-r-0",
        selected && "outline-2 -outline-offset-2 outline-topbar",
      )}
    >
      <header className="flex shrink-0 items-start gap-0.5 border-b border-line py-1.5 pl-3 pr-1">
        <button
          type="button"
          aria-pressed={selected}
          title={t("dup.selectFile", { path: member.path })}
          onClick={() => onSelectFile(index)}
          className="min-w-0 flex-1 cursor-pointer rounded-sm border-0 bg-transparent p-0 text-left text-fg focus-visible:outline-2 focus-visible:outline-focus"
        >
          <span className="flex items-center gap-1.5">
            <Letter index={index} bridge={bridge} />
            <span className="min-w-0 flex-1 truncate font-semibold">
              {label}
            </span>
          </span>
          <span className="block truncate text-[11.5px] text-fg-2">
            {basename(member.path)} ·{" "}
            {t("dup.lineRange", { from: member.start, to: member.end })}
          </span>
        </button>
        <Button
          size="icon"
          variant="ghost"
          aria-label={`${t("ai.copyCode")}: ${member.path}`}
          title={t("ai.copyCode")}
          disabled={loaded.status !== "ready"}
          onClick={() =>
            loaded.status === "ready" &&
            copyText(
              `${member.path}:${member.start}-${member.end}\n${own(loaded.data.lines, loaded.data.start || member.start).join("\n")}`,
              t("ai.codeCopied"),
              t("common.copyFailed"),
            )
          }
        >
          <Copy aria-hidden size={14} />
        </Button>
        <Button
          size="icon"
          variant="ghost"
          aria-label={`${t("code.openSource")}: ${member.path}`}
          title={t("code.openSource")}
          onClick={() =>
            bridge.openSource({
              path: member.path,
              line: member.start,
              language: item.language,
            })
          }
        >
          <ExternalLink aria-hidden size={14} />
        </Button>
        {onHide && (
          <Button
            size="icon"
            variant="ghost"
            aria-label={t("rw.hideFile", { path: member.path })}
            title={t("rw.hideFile", { path: member.path })}
            onClick={onHide}
          >
            <X aria-hidden size={14} />
          </Button>
        )}
      </header>
      <LoadState
        state={loaded}
        loading={t("common.loading")}
        retry={t("common.retry")}
      >
        {(source) => (
          <>
            <CodeView
              lines={source.lines}
              start={source.start || member.start}
              language={item.language}
              marks={marks}
              block={block}
              label={`${t("compare.code")}: ${member.path}`}
              className="min-h-0 flex-1"
            />
            {(source.truncated || member.codeTruncated) && (
              <p className="m-0 border-t border-line p-2 text-xs text-fg-2">
                {t("code.truncated")}
              </p>
            )}
          </>
        )}
      </LoadState>
    </section>
  );
}

/** The detector's differences, each one a jump to its line in every file. */
function Differences({
  item,
  file,
  bridge,
  onReveal,
}: {
  item: DuplicateFinding;
  file: number;
  bridge: Bridge;
  onReveal(difference: Difference): void;
}) {
  const { t } = bridge;
  const evidence = item.evidence;
  const differences = evidence?.differences ?? [];
  if (!differences.length)
    return (
      <p className="m-0 border-t border-line py-2 text-xs text-fg-2">
        {t("rw.noDifferences")}
      </p>
    );
  return (
    <Section title={t("rw.differences", { n: evidence?.distinct ?? 0 })}>
      <ul className="m-0 flex list-none flex-col gap-1 p-0">
        {differences.map((difference, index) => (
          <li key={index} className="flex items-start gap-2 text-xs">
            <span aria-hidden className="pt-0.5 font-bold text-danger">
              ≠
            </span>
            <span className="min-w-0 flex-1">
              <span className="block">{t(`rw.kind.${difference.kind}`)}</span>
              <span className="block break-all font-mono text-fg-2">
                {difference.values[file]} →{" "}
                {[
                  ...new Set(difference.values.filter((_, at) => at !== file)),
                ].join(", ")}
              </span>
            </span>
            {difference.lines[file] ? (
              <Button
                size="sm"
                variant="ghost"
                className="h-6 font-mono text-[11.5px] text-fg-2"
                aria-label={t("rw.goToLine", { line: difference.lines[file] })}
                onClick={() => onReveal(difference)}
              >
                {t("rw.line", { n: difference.lines[file] })}
              </Button>
            ) : null}
          </li>
        ))}
      </ul>
      {evidence && evidence.distinct > differences.length && (
        <p className="m-0 mt-1 text-xs text-fg-2">
          {t("rw.differencesListed", {
            shown: differences.length,
            total: evidence.distinct,
          })}
        </p>
      )}
    </Section>
  );
}

export function DuplicateWorkspace(
  props: WorkspaceProps & { item: DuplicateFinding },
) {
  const { item, bridge, onSelectFile, onSaved, onBack } = props;
  const { t } = bridge;
  const file = Math.min(Math.max(props.file, 0), item.members.length - 1);
  // Not keyed on `item`: a saved review replaces it, and new marks would colour the code again.
  const marks = useMemo(
    () => differenceMarks(item.members.length, item.evidence, bridge),
    [item.members.length, item.evidence, bridge],
  );
  const columns = useRef<HTMLDivElement>(null);
  // Files closed from the comparison; choosing one in the list brings it back.
  const [hidden, setHidden] = useState<number[]>([]);
  const visible = item.members
    .map((_, index) => index)
    .filter((index) => !hidden.includes(index));
  const labels = useMemo(
    () => distinctLabels(item.members.map((member) => member.path)),
    [item.members],
  );
  // Members in one file share a label; their first line tells them apart.
  const ambiguous = (label: string) =>
    labels.filter((other) => other === label).length > 1;
  // Whose decision the review edits: the whole group (null) or one file.
  const [scope, setScope] = useState<number | null>(null);
  const member = scope === null ? undefined : item.members[scope];
  const memberReview = member?.review;
  // Every file in the same state says nothing a per-file list would add.
  const mixed =
    new Set(item.members.map((m) => m.review?.state ?? item.state)).size > 1;
  const reviewed = memberReview
    ? { ...item, ...memberReview, history: memberReview.history }
    : item;
  const memberSaved = (index: number) => (review: Review) =>
    onSaved({
      members: item.members.map((m, i) => (i === index ? { ...m, review } : m)),
    });

  const select = (index: number) => {
    setHidden(hidden.filter((other) => other !== index));
    onSelectFile(index);
  };
  // Bring every closed file back, or keep only the selected one; each is off when it would change nothing.
  const showAll = () => setHidden([]);
  const onlySelected = () =>
    setHidden(
      item.members.map((_, index) => index).filter((index) => index !== file),
    );
  const allShown = hidden.length === 0;
  const onlyOne = visible.length === 1 && visible[0] === file;
  // Every file scrolls to its own line of the difference.
  const reveal = (difference: Difference) =>
    columns.current?.querySelectorAll("[data-member]").forEach((column) => {
      const line = difference.lines[Number(column.getAttribute("data-member"))];
      if (line) revealLine(column, line);
    });

  const files = (
    <PaneBody
      as="nav"
      label={t("dup.fileListLabel")}
      footer={<BackButton bridge={bridge} onBack={onBack} />}
    >
      {item.members.length > 1 && (
        <div
          role="group"
          aria-label={t("rw.fileActions")}
          className="flex flex-col gap-1 px-3 pb-1.5 pt-0.5"
        >
          <span className="text-[11.5px] tabular-nums text-fg-2">
            {t("rw.openCount", {
              n: visible.length,
              total: item.members.length,
            })}
          </span>
          <span className="flex flex-wrap gap-1">
            <Button
              size="sm"
              variant="ghost"
              className="h-6 px-1.5 text-[12px]"
              disabled={allShown}
              title={t(allShown ? "rw.allShown" : "rw.showAllHint")}
              onClick={showAll}
            >
              <Eye aria-hidden size={13} />
              {t("rw.showAll")}
            </Button>
            <Button
              size="sm"
              variant="ghost"
              className="h-6 px-1.5 text-[12px]"
              disabled={onlyOne}
              title={t(onlyOne ? "rw.onlyOneShown" : "rw.closeOthersHint", {
                letter: fileLetter(file),
              })}
              onClick={onlySelected}
            >
              <EyeOff aria-hidden size={13} />
              {t("rw.closeOthers")}
            </Button>
          </span>
        </div>
      )}
      <ul className="m-0 flex list-none flex-col gap-0.5 px-1.5 pb-2 pt-1">
        {item.members.map((member, index) => {
          const closed = hidden.includes(index);
          return (
            <li key={`${member.path}:${member.start}`}>
              <button
                type="button"
                aria-current={index === file ? "true" : undefined}
                title={`${member.path}:${range(member)} · ${member.name}`}
                onClick={() => select(index)}
                className={cn(
                  "flex w-full cursor-pointer items-start gap-2 rounded-ui border-0 px-2 py-1.5 text-left hover:bg-hover focus-visible:outline-2 focus-visible:outline-focus",
                  // Shown files read plainly; a closed one fades, as if switched off.
                  closed ? "text-fg-2 opacity-60 hover:opacity-100" : "text-fg",
                  index !== file && "bg-transparent",
                  index === file &&
                    "bg-hover font-semibold shadow-[inset_2px_0_0_var(--primary)]",
                )}
              >
                <Letter index={index} bridge={bridge} dim={closed} />
                <span className="min-w-0 flex-1">
                  <span
                    className={cn(
                      "block truncate",
                      closed && "line-through decoration-1",
                    )}
                  >
                    {labels[index]}
                  </span>
                  <span className="block truncate text-[11px] font-normal text-fg-2">
                    {ambiguous(labels[index])
                      ? `${t("dup.lineRange", { from: member.start, to: member.end })}`
                      : basename(member.path)}
                  </span>
                </span>
                {closed && (
                  <EyeOff aria-hidden size={14} className="mt-px shrink-0" />
                )}
                <span className="sr-only">
                  {closed ? t("rw.fileClosed") : t("rw.fileOpen")}
                </span>
              </button>
            </li>
          );
        })}
      </ul>
    </PaneBody>
  );

  const comparison = (
    <div
      ref={columns}
      role="region"
      aria-label={t("dup.compareTitle")}
      tabIndex={0}
      className="flex h-full min-h-0 overflow-x-auto bg-code focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-focus"
    >
      {visible.map((index) => (
        <FileColumn
          key={`${item.members[index].path}:${item.members[index].start}`}
          item={item}
          index={index}
          label={labels[index]}
          selected={index === file}
          marks={marks[index]}
          props={props}
          onHide={
            visible.length > 1 ? () => setHidden([...hidden, index]) : undefined
          }
        />
      ))}
    </div>
  );

  const review = (
    <PaneBody as="aside" label={t("rw.review")}>
      <div className="flex flex-col gap-3 px-3 pb-3">
        {item.members.some((m) => m.review) && (
          <label className="flex flex-col gap-1 text-xs font-medium text-fg-2">
            {t("dup.reviewScope")}
            <select
              value={scope === null ? "" : String(scope)}
              onChange={(event) =>
                setScope(
                  event.target.value === "" ? null : Number(event.target.value),
                )
              }
              className="h-8 w-full rounded-ui border border-control bg-surface px-2 text-[13px] text-fg focus-visible:outline-2 focus-visible:outline-focus"
            >
              <option value="">{t("dup.reviewAll")}</option>
              {item.members.map((m, index) =>
                m.review ? (
                  <option key={`${m.path}:${m.start}`} value={index}>
                    {`${fileLetter(index)} · ${labels[index]} · ${bridge.stateLabel(m.review.state, "duplicate")}`}
                  </option>
                ) : null,
              )}
            </select>
          </label>
        )}
        <ReviewPanel
          item={reviewed}
          bridge={bridge}
          onSaved={
            scope !== null && memberReview ? memberSaved(scope) : onSaved
          }
        >
          {scope !== null && member ? (
            <div className="flex flex-col gap-1.5 rounded-ui border border-line bg-elevated p-2">
              <span className="flex items-center gap-1 text-xs font-semibold text-fg">
                <Letter index={scope} bridge={bridge} />
                {basename(member.path)}
              </span>
              <p className="m-0 text-xs text-fg-2">
                {t("dup.memberDecision", { letter: fileLetter(scope) })}
              </p>
            </div>
          ) : mixed ? (
            <div className="flex flex-col gap-1.5 rounded-ui border border-line p-2">
              <span className="text-xs font-semibold text-fg">
                {t("dup.decisionTarget")}
              </span>
              <ul className="m-0 flex list-none flex-col gap-1 p-0">
                {item.members.map((m, index) => (
                  <li
                    key={`${m.path}:${m.start}`}
                    title={`${m.path}:${range(m)}`}
                    className="flex items-center gap-1.5 text-xs"
                  >
                    <Letter index={index} bridge={bridge} />
                    <span className="min-w-0 flex-1 truncate text-fg-2">
                      {labels[index]}
                    </span>
                    {m.review && (
                      <Badge tone={stateTone(m.review.state)}>
                        {bridge.stateLabel(m.review.state, "duplicate")}
                      </Badge>
                    )}
                  </li>
                ))}
              </ul>
              <p className="m-0 text-xs text-fg-2">
                {t("dup.groupDecision", { n: item.members.length })}
              </p>
            </div>
          ) : (
            <p className="m-0 text-xs text-fg-2">
              {t("dup.groupDecision", { n: item.members.length })}
            </p>
          )}
        </ReviewPanel>
        <ActionGroup label={t("rw.aiTools")}>
          <Button
            size="sm"
            onClick={() =>
              copyText(
                bridge.aiBrief(item),
                t("ai.copied"),
                t("common.copyFailed"),
              )
            }
          >
            <CopyCheck aria-hidden size={14} />
            {t("ai.copy.duplicate")}
          </Button>
        </ActionGroup>
        <Caution>{t("dup.caution")}</Caution>
        <div>
          <Differences
            item={item}
            file={file}
            bridge={bridge}
            onReveal={reveal}
          />
          <Section title={t("dup.evidence")}>
            <dl className="m-0 grid grid-cols-[max-content_1fr] gap-x-3 gap-y-1">
              <dt className="text-fg-2">{t("dup.method")}</dt>
              <dd className="m-0">
                {t("dup.methodTokens", {
                  mode: item.method?.normalization || "—",
                })}
              </dd>
              <dt className="text-fg-2">{t("dup.verdictLabel")}</dt>
              <dd className="m-0">{t(`dup.verdict.${item.verdict}`)}</dd>
              <dt className="text-fg-2">{t("dup.size")}</dt>
              <dd className="m-0">
                {t("dup.sizeValue", { lines: item.lines, tokens: item.tokens })}
              </dd>
              <dt className="text-fg-2">{t("dup.priority")}</dt>
              <dd className="m-0">
                {t(`dup.priority.${item.priority}`)}
                {item.priorityReason ? ` — ${item.priorityReason}` : ""}
              </dd>
              <dt className="text-fg-2">{t("dup.scope")}</dt>
              <dd className="m-0">{t(`dup.scope.${item.scope}`)}</dd>
            </dl>
            {item.reasons?.length ? (
              <ul className="m-0 mt-2 pl-4">
                {item.reasons.map((reason) => (
                  <li key={reason}>{t(`dup.reason.${reason}`)}</li>
                ))}
              </ul>
            ) : null}
            <p className="m-0 mt-2 text-xs text-fg-2">
              {t("dup.noSimilarity")}
            </p>
            {item.analysis && (
              <details className="mt-2">
                <summary className="cursor-pointer">
                  {t("dup.technical")}
                </summary>
                <pre className="m-0 mt-1 max-h-64 overflow-auto whitespace-pre font-mono text-[11.5px]">
                  {item.analysis}
                </pre>
              </details>
            )}
          </Section>
          <Section
            title={`${t("review.history")} (${reviewed.history?.length ?? 0})`}
          >
            <History events={reviewed.history} bridge={bridge} />
          </Section>
        </div>
      </div>
    </PaneBody>
  );

  return (
    <Workspace
      bridge={bridge}
      icon={<Copy size={15} />}
      heading={
        item.number
          ? t("find.number.duplicate", { n: item.number })
          : t("common.duplicate")
      }
      title={item.title}
      layoutId="review-duplicate"
      summary={
        <>
          <span>
            {t("dup.meta", {
              locations: t(
                item.memberCount === 1
                  ? "dup.locationCount"
                  : "dup.locationsCount",
                { n: item.memberCount },
              ),
              files: t(
                item.fileCount === 1 ? "dup.fileCount" : "dup.filesCount",
                { n: item.fileCount },
              ),
              lines: item.lines,
              tokens: item.tokens,
            })}
          </span>
          <Badge tone={item.verdict === "real" ? "success" : "warning"}>
            {t(`dup.verdict.${item.verdict}`)}
          </Badge>
        </>
      }
      legend={
        <>
          <Swatch className="bg-match">{t("rw.matchLegend")}</Swatch>
          <Swatch className="bg-diff" glyph="≠">
            {t("rw.diffLegend")}
          </Swatch>
        </>
      }
      panes={[
        {
          id: "files",
          label: t("dup.fileListLabel"),
          minSize: 150,
          defaultSize: "14",
          content: files,
        },
        {
          id: "comparison",
          label: t("rw.comparison"),
          minSize: 360,
          defaultSize: "64",
          content: comparison,
          stacked: "h-[75vh]",
        },
        {
          id: "review",
          label: t("rw.review"),
          minSize: 260,
          defaultSize: "22",
          content: review,
        },
      ]}
    />
  );
}
