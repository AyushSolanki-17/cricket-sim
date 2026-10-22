"use client";

import { useEffect, type ReactNode } from "react";
import type { MatchView } from "@cricket-sim/engine";
import { playerName } from "@/components/tracking/ball-tracking";
import { overs } from "@/game/format";
import { milestoneTitle, type Highlight, type Moment } from "@/game/highlights";
import { dismissalLine, dismissalTitle } from "@/game/wicket";

/** Stumps with the bails knocked off; the CSS animation is dropped for reduced motion. */
function FallingStumps() {
  return (
    <svg className="highlight-icon wicket-stumps" viewBox="0 0 48 56" aria-hidden="true">
      <rect className="wicket-stump" x="9" y="14" width="5" height="40" rx="2" />
      <rect className="wicket-stump" x="21.5" y="14" width="5" height="40" rx="2" />
      <rect className="wicket-stump" x="34" y="14" width="5" height="40" rx="2" />
      <rect className="wicket-bail left" x="9" y="9" width="15" height="3.5" rx="1.75" />
      <rect className="wicket-bail right" x="24" y="9" width="15" height="3.5" rx="1.75" />
    </svg>
  );
}

/** A badge carrying the milestone or haul figure. */
function Badge({ text }: { text: string }) {
  return (
    <span className="highlight-icon highlight-badge" aria-hidden="true">
      {text}
    </span>
  );
}

type Line = { icon: ReactNode; title: string; subject: string; figures: string; detail: string | null };

function describe(moment: Moment, view: MatchView, highlight: Highlight): Line {
  const name = (id: number) => playerName(view, id)?.name ?? `Player ${id}`;
  const { record } = highlight.delivery;
  if (moment.type === "wicket") {
    const card = view.innings[record.innings]?.batters.find((batter) => batter.id === moment.wicket.batter);
    return {
      icon: <FallingStumps />,
      title: dismissalTitle(moment.wicket.kind),
      subject: name(moment.wicket.batter),
      figures: card ? `${card.runs} (${card.balls})` : "",
      detail: dismissalLine(moment.wicket, record.bowler, name),
    };
  }
  if (moment.type === "batting")
    return {
      icon: <Badge text={String(moment.milestone)} />,
      title: milestoneTitle(moment.milestone),
      subject: name(moment.batter),
      figures: `${moment.runs} (${moment.balls})`,
      detail: `${moment.fours} ${moment.fours === 1 ? "four" : "fours"} · ${moment.sixes} ${moment.sixes === 1 ? "six" : "sixes"}`,
    };
  return {
    icon: <Badge text={`${moment.wickets}W`} />,
    title: `${moment.wickets}-wicket haul`,
    subject: name(moment.bowler),
    figures: `${moment.wickets}/${moment.runs}`,
    detail: `${overs(moment.legalBalls)} overs`,
  };
}

/** Wickets and milestones over the stage. It reads the engine's rules decision and scorecard only. */
export function HighlightBanner({
  highlight,
  view,
  reducedMotion,
  onDismiss,
}: {
  highlight: Highlight;
  view: MatchView;
  reducedMotion: boolean;
  onDismiss(): void;
}) {
  useEffect(() => {
    function keyboard(event: KeyboardEvent) {
      if (event.key === "Escape") onDismiss();
    }
    window.addEventListener("keydown", keyboard);
    return () => window.removeEventListener("keydown", keyboard);
  }, [onDismiss]);
  const { record, score } = highlight.delivery;
  const [lead, ...rest] = highlight.moments.map((moment) => ({ moment, line: describe(moment, view, highlight) }));
  if (!lead) return null;
  const eyebrow = lead.moment.type === "wicket" ? "WICKET" : "MILESTONE";
  return (
    <div
      className={`highlight-banner ${lead.moment.type}${reducedMotion ? " still" : ""}`}
      role="status"
      data-testid="highlight-banner"
      data-moments={highlight.moments.map((moment) => moment.type).join(" ")}
    >
      <div className="highlight-lead">
        {lead.line.icon}
        <div className="highlight-body">
          <p className="highlight-eyebrow">
            {eyebrow} · {record.over}.{record.ball} · {score.runs}/{score.wickets}
          </p>
          <h2 className="highlight-title">{lead.line.title}</h2>
          <p className="highlight-subject">
            <strong>{lead.line.subject}</strong>
            {lead.line.figures && <span className="highlight-figures"> {lead.line.figures}</span>}
          </p>
          {lead.line.detail && <p className="highlight-detail">{lead.line.detail}</p>}
        </div>
      </div>
      {rest.map(({ moment, line }) => (
        <p key={moment.type} className={`highlight-extra ${moment.type}`}>
          <strong>{line.title}</strong> · {line.subject} <span className="highlight-figures">{line.figures}</span>
          {line.detail && <span className="highlight-detail"> · {line.detail}</span>}
        </p>
      ))}
      <button type="button" className="highlight-close" onClick={onDismiss} aria-label="Dismiss highlight">
        <span aria-hidden="true">×</span>
      </button>
    </div>
  );
}
