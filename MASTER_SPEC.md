# Cricket Tactics Simulator
## Master Game Design, Simulation, Engineering, and Competitive Systems Specification

**Document status:** Foundational product specification  
**Version:** 1.0  
**Date:** 18 October 2026  
**Working title:** Cricket Tactics Simulator (CTS)  
**Product type:** Strategy-first cricket simulation and management game  
**Primary target:** PC, keyboard/mouse first; controller and handheld support considered in UX design  
**Visual direction:** High-quality 2D tactical presentation, clear animations, strong information design; no dependency on photorealistic 3D  
**Design principle:** The player controls cricket decisions, not real-time avatar movement  
**Licensing principle:** Original fictional teams, players, competitions, grounds, branding, and assets by default

> This is the intended full-game specification, not an MVP checklist. Implementation may be phased, but architecture and data models must not unnecessarily prevent the complete game described here.

---

# 1. Executive Summary

Cricket Tactics Simulator is a deep, interactive cricket strategy game in which every delivery is the consequence of tactical intent, player skill, execution variation, environmental conditions, physical interaction, fielding, running, and the Laws of Cricket.

The player does not directly steer a batter or bowler through a 3D action game. Instead, the player prepares plans, chooses deliveries and batting responses, positions fielders, manages resources, reads opponents, and adapts to the evolving match. A delivery is then simulated and resolved by the game engine.

The game must not reduce cricket to a sequence of independent dice rolls. Outcomes must follow a coherent causal chain. An intended yorker can miss its target because of the bowler's skill and fatigue; the actual delivery then reaches the batter with a specific trajectory; the batter perceives and responds to that actual ball; contact or a miss follows from technique and timing; the ball travels through the ground geometry; fielders attempt to intercept it; running and throwing determine additional outcomes; and the rules engine adjudicates the delivery and updates the match.

The game is designed to support:

- T20, One Day International-style cricket, and Test cricket.
- Tactical batting, bowling, field setting, running, captaincy, and resource management.
- Distinct fictional players with measurable skills, weaknesses, tendencies, temperament, fatigue, and development.
- Stadiums with different ground dimensions and boundary geometry.
- Weather, atmosphere, pitch conditions, surface wear, ball age and condition, swing, seam, spin, reverse swing, and other relevant interactions.
- A competitive opponent AI that uses the same simulation rules as the player and adapts to observed behaviour.
- Single-match play, tournaments, leagues, long-form career management, player development, and online competitive modes.
- Detailed commentary, tactical replays, wagon wheels, pitch maps, statistical analysis, and explanations of outcomes.
- Reproducible simulations, rigorous testing, transparent competitive rules, and configurable simulation parameters.

The intended product is a complete strategy game with enough depth for serious cricket fans and enough clarity for new players to understand why decisions succeed or fail.

## 1.1 Product pillars

1. **Causal simulation:** Outcomes arise from state, decisions, skill, execution, physics approximations, fielding, and rules.
2. **Meaningful tactics:** The player makes decisions that change expected outcomes; no single tactic dominates every situation.
3. **Cricket authenticity:** Laws, format-specific regulations, and cricket logic are modelled explicitly and tested.
4. **Opponent intelligence:** AI plans, observes, adapts, and makes understandable strategic choices.
5. **Readable consequences:** The game explains what happened without concealing important mechanics behind arbitrary randomness.
6. **Competitive integrity:** Ranked play uses deterministic replayable simulation, consistent rules, fair matchmaking, and server-authoritative outcomes.
7. **Extensibility:** New formats, grounds, tactics, competitions, and simulation improvements can be added without rewriting the whole game.
8. **Data-driven design:** Player attributes, pitch profiles, ground geometry, and model parameters are configuration-driven and versioned.
9. **Performance with rigor:** A match should be computationally inexpensive enough for fast simulations, AI planning, statistics, and career progression.
10. **Original identity:** The game uses original art, names, audio, and fictional cricket properties unless appropriate licenses are secured.

---

# 2. Product Definition and Boundaries

## 2.1 What the game is

A strategy-first cricket simulator combining:

- Ball-by-ball match simulation.
- Tactical decision-making.
- Cricket rules and situational judgement.
- Player and team management.
- Match preparation and opponent analysis.
- Long-term progression.
- Optional online competitive play.
- Statistical and explanatory tools.

## 2.2 What the game is not

The core experience is not:

- A real-time batting timing game.
- A reflex-driven bowling meter game.
- A photorealistic 3D player-control game.
- A collection of scripted wicket and boundary animations.
- A simulation where a selected delivery automatically achieves its intended result.
- A management spreadsheet disconnected from the action on the pitch.
- A language-model-generated commentary product with no underlying simulation.
- A game that silently gives the AI stronger players or hidden outcome bonuses.

## 2.3 Intended audiences

- Cricket fans who enjoy tactical detail.
- Strategy and management game players.
- Players interested in cricket laws, tactics, and statistics.
- Competitive players who want skill expression through planning and adaptation.
- Simulation enthusiasts who enjoy inspecting and understanding systems.
- Career-mode players who want to build a team over multiple seasons.

## 2.4 Design priorities

When goals conflict, use this priority order:

1. Correct state transitions and rules.
2. Causal coherence and reproducibility.
3. Meaningful tactical choices.
4. Plausible cricket outcomes and statistical calibration.
5. Competitive fairness.
6. Clear feedback and usability.
7. Presentation polish.
8. Additional content volume.

Visual polish must not be used to conceal a weak simulation.

---

# 3. Core Gameplay Loop

## 3.1 Pre-match

The player:

1. Selects a team and squad.
2. Reviews player attributes, form, fitness, handedness, bowling types, and tactical tendencies.
3. Inspects the ground, boundary geometry, pitch report, weather forecast, and expected match conditions.
4. Selects the playing XI and wicketkeeper.
5. Chooses batting order, captain, bowling roles, and contingency plans.
6. Reviews the opponent's known tendencies and available scouting information.
7. Chooses match strategy, subject to the rules and information actually available.

Information should have provenance. A pre-match report may be uncertain, incomplete, or wrong. The player must not receive perfect knowledge of hidden pitch properties or the opponent's private plans unless a game mode explicitly allows it.

## 3.2 During an innings

The player continuously balances:

- Runs versus wicket risk.
- Attack versus defence.
- Boundary attempts versus strike rotation.
- New-batter vulnerability versus established-batter opportunity.
- Bowler quality versus fatigue and remaining overs.
- Wicket-taking fields versus boundary protection.
- Immediate scoring versus future resources.
- Current matchup versus future overs and phases.
- Tactical surprise versus predictable consistency.

The game should make these decisions understandable without making them trivial.

## 3.3 Between deliveries

Depending on the game mode, the player can:

- Select or confirm the next bowler delivery.
- Define a multi-ball bowling plan.
- Set line, length, pace, movement, and variation intent.
- Adjust the field.
- Set batting intent and shot preferences.
- Choose running and strike-rotation policies.
- Review the previous delivery.
- Inspect the match state and opponent tendencies.
- Allow a saved plan to continue automatically.
- Pause and inspect tactical information.

Ranked modes may restrict pauses, planning time, or post-delivery analysis to ensure fair play.

## 3.4 Between overs, innings, and sessions

The player can:

- Change bowlers and manage bowling quotas.
- Review fatigue, ball condition, and pitch state.
- Reconfigure fields and bowling plans.
- Adjust the batting order when rules allow.
- Review scoring patterns and dismissal risks.
- Make declarations or enforce a follow-on where permitted.
- Manage breaks, rain interruptions, and revised targets according to the selected competition rules.

## 3.5 Post-match

The game presents:

- Result and scorecards.
- Fall of wickets.
- Partnerships and phase-by-phase scoring.
- Bowling figures and spell summaries.
- Pitch maps and wagon wheels.
- Shot and delivery distributions.
- Fielding contributions and missed opportunities.
- Win-probability timeline, clearly labelled as a model estimate.
- Tactical decision review.
- Counterfactual analysis where available.
- Player development and career consequences.
- A complete replay identifier and simulation version for debugging or sharing.

---

# 4. Match Formats and Laws

The rules engine must be independent of the physics engine and the interface. Rules are explicit, versioned, testable, and selected through a competition ruleset.

The game must not hard-code one competition's regulations as universal cricket law. The Laws of Cricket and competition playing conditions can differ. Each supported ruleset must document the authority and version it follows.

## 4.1 Shared rules foundation

Support, where applicable to the selected ruleset:

- Innings, overs, legal balls, wickets, and innings completion.
- Runs off the bat.
- Boundaries and overthrows.
- Byes and leg-byes.
- Wides and no-balls.
- Penalty runs where applicable.
- Bowler-end and striker-end transitions.
- Strike changes resulting from completed runs and the applicable over-ending rules.
- Dismissals: bowled, caught, caught and bowled, LBW, stumped, run out, hit wicket, hit the ball twice, obstructing the field, timed out, retired out, and other applicable forms.
- No-dismissal conditions and restrictions attached to specific dismissal types.
- Dead ball and interruption states.
- Ball replacement and damaged-ball handling where specified.
- Appeals and decisions where the selected ruleset requires them.
- Retirements, injuries, substitutions, concussion replacements, and fielding substitutes where permitted.
- End-of-over and end-of-innings transitions.
- Rain interruptions and revised targets where applicable.
- Super overs or tie-breakers where configured by the competition.
- Penalty and disciplinary rules when included in the intended game mode.

Every rule must be represented by explicit preconditions, effects, and tests.

## 4.2 T20

The T20 ruleset should include configurable competition-specific:

- Innings over limit.
- Powerplay overs and fielding restrictions.
- Maximum overs per bowler.
- Wides and no-ball penalties.
- Free-hit rules where applicable.
- Boundary and catch rules.
- Rain-reduced innings and target calculations.
- Super-over and tie procedures.
- Substitution and squad regulations.
- Strategic phases, such as powerplay, middle overs, and death overs.

Do not assume all T20 competitions use identical regulations.

T20 strategy must emphasize resource allocation, wicket preservation versus acceleration, matchups, specialist overs, boundary geometry, powerplay exploitation, death-over execution, and defending targets.

## 4.3 One Day International-style cricket

Support:

- Longer limited-overs innings.
- Format-specific fielding restrictions and powerplay rules.
- Bowling quotas.
- Rain-reduced innings and revised target rules.
- Batting acceleration across phases.
- Resource-aware target chasing.
- Partnerships and wickets as limited resources.
- Competition-specific tie-breakers and playing conditions.

The implementation should distinguish generic one-day rules from the exact regulations of a chosen competition.

## 4.4 Test cricket

Test cricket is not simply a T20 match with more overs. It needs a dedicated long-form match state.

Support:

- Two innings per side, subject to match rules and innings progression.
- Follow-on calculations and enforcement where applicable.
- Declarations and forfeitures where permitted.
- No fixed innings over limit unless a competition ruleset specifies otherwise.
- Sessions, days, breaks, scheduled close of play, and overs remaining in the day.
- New-ball eligibility and selection under the ruleset.
- Changing weather, light, pitch wear, ball condition, and player fatigue across days.
- Draws, ties, and win/loss results.
- Time management when batting for a draw or trying to force a result.
- Tactical declaration decisions.
- Bowling spells, recovery, rotation, and workload management.
- Overnight state persistence.
- Match situations involving lead, deficit, target, wickets remaining, and time remaining.
- Follow-on decisions based on the configured rules.
- Session-by-session strategic planning.

The pitch and ball must evolve continuously across the match, not reset at the end of a day.

## 4.5 Rules-engine invariants

Examples of invariants that must always hold:

- The score cannot decrease because of a normal delivery resolution.
- A legal ball advances the over count; a delivery that does not count as a legal ball does not advance it.
- Wickets credited to a bowler must follow the selected ruleset.
- A batter cannot be dismissed in a way that the selected ruleset prohibits for the event.
- The strike, ends, and over progression must follow the actual completed events and applicable laws.
- An innings ends only when a valid terminal condition is met.
- A match result must be consistent with innings, targets, and format rules.
- Replaying the same initial state, commands, ruleset version, engine version, and random seed must reproduce the same result.

The engine must include property-based tests for state transitions, not only hand-written example tests.

---

# 5. Simulation Architecture

## 5.1 Separation of concerns

The codebase must separate:

1. Domain model and match state.
2. Rules and adjudication.
3. Tactical decision systems.
4. Player skill and execution models.
5. Delivery and ball-flight simulation.
6. Bat-ball interaction.
7. Ground interaction.
8. Fielding and running.
9. Environmental state.
10. AI planning and opponent modelling.
11. Statistics and analytics.
12. Presentation and animation.
13. Save/replay and event logs.
14. Networking and competitive validation.

The UI must not own match rules. Animation must not decide whether a wicket occurred. Commentary must not invent match events. The AI must issue legal decisions through the same interfaces available to a human player.

## 5.2 Proposed module layout

```text
cricket-tactics-simulator/
├── AGENTS.md
├── README.md
├── LICENSE
├── CONTRIBUTING.md
├── CMakeLists.txt
├── pyproject.toml
├── docs/
│   ├── product/
│   │   ├── GAME_DESIGN.md
│   │   ├── PLAYER_EXPERIENCE.md
│   │   ├── COMPETITIVE_DESIGN.md
│   │   └── ACCESSIBILITY.md
│   ├── simulation/
│   │   ├── SIMULATION_SPEC.md
│   │   ├── PHYSICS_MODELS.md
│   │   ├── PLAYER_MODELS.md
│   │   ├── PITCH_AND_BALL.md
│   │   ├── FIELDING_AND_RUNNING.md
│   │   ├── RULES_ENGINE.md
│   │   └── CALIBRATION.md
│   ├── ai/
│   │   ├── OPPONENT_AI.md
│   │   ├── PLANNING_AND_SEARCH.md
│   │   └── EVALUATION.md
│   ├── engineering/
│   │   ├── ARCHITECTURE.md
│   │   ├── DATA_SCHEMAS.md
│   │   ├── DETERMINISM.md
│   │   ├── PERFORMANCE.md
│   │   ├── SECURITY.md
│   │   └── ADR/
│   ├── content/
│   │   ├── PLAYER_AUTHORING.md
│   │   ├── GROUND_AUTHORING.md
│   │   └── RULESET_AUTHORING.md
│   └── testing/
│       ├── TEST_STRATEGY.md
│       ├── STATISTICAL_VALIDATION.md
│       └── ACCEPTANCE_CRITERIA.md
├── engine/
│   ├── include/
│   ├── src/
│   │   ├── domain/
│   │   ├── rules/
│   │   ├── tactics/
│   │   ├── players/
│   │   ├── delivery/
│   │   ├── ballistics/
│   │   ├── contact/
│   │   ├── ground/
│   │   ├── fielding/
│   │   ├── running/
│   │   ├── environment/
│   │   ├── ai/
│   │   ├── analytics/
│   │   ├── replay/
│   │   └── serialization/
│   └── tests/
├── frontend/
│   ├── app/
│   ├── components/
│   ├── screens/
│   ├── visualization/
│   └── tests/
├── tools/
│   ├── simulation_runner/
│   ├── calibration/
│   ├── replay_inspector/
│   ├── data_validation/
│   └── benchmark/
├── data/
│   ├── schemas/
│   ├── rulesets/
│   ├── players/
│   ├── teams/
│   ├── grounds/
│   ├── pitches/
│   └── weather_profiles/
├── scripts/
├── tests/
│   ├── integration/
│   ├── regression/
│   ├── statistical/
│   └── scenarios/
└── assets/
    ├── original/
    ├── audio/
    └── fonts/
```

The exact folder layout may change after architecture review, but ownership boundaries and testability must remain.

## 5.3 Preferred technical direction

- **Core simulation:** Rust (decided 18 October 2026, replacing the original C++20 proposal), with a small, explicit dependency set. Transcendental math goes through the pure-Rust `libm` crate for cross-platform determinism.
- **Build:** Cargo workspace.
- **Testing:** `cargo test` with unit, property-style, scenario and whole-match invariant tests, plus the `sim-runner batch` statistical harness.
- **Python research tools:** Python, NumPy, pandas, SciPy, and plotting tools for calibration and analysis, consuming the engine's JSON event logs.
- **Rust/Python bridge:** PyO3 only if it provides a real benefit for research and batch evaluation.
- **Desktop/web bridge:** the same engine crate compiles natively (Tauri desktop, server) and to WebAssembly (browser).
- **UI:** TypeScript and React for a desktop-friendly 2D tactical interface; choose a packaging strategy after validating deployment needs.
- **Rendering:** SVG and Canvas for diagrams and field maps; a 2D game/rendering library may be added for animation if needed.
- **Configuration:** Versioned JSON or YAML with schema validation. Use one canonical serialization representation for saved match state.
- **Randomness:** A documented, deterministic pseudorandom generator with explicit independent streams or keyed randomness.
- **Persistence:** SQLite for local profiles and career saves initially; a server database for online services.
- **Telemetry:** Opt-in, privacy-conscious, and not required for offline play.
- **CI:** Build, unit tests, integration tests, static analysis, sanitizers, formatting, dependency checks, and replay regression tests.

The final technology decisions must be captured in Architecture Decision Records (ADRs). Do not introduce a complex distributed backend for a game whose simulation can initially run locally.

---

# 6. Match State and Domain Model

## 6.1 Match state

The match state must include at least:

- Match and ruleset identifiers and versions.
- Engine and simulation-model versions.
- Teams, squads, playing XI, substitutes, captain, wicketkeeper.
- Current innings and innings history.
- Batting and bowling sides.
- Striker, non-striker, bowler, and ends.
- Score, wickets, legal balls, overs, extras, and targets.
- Batter statistics and dismissal state.
- Bowler figures, spell, quota, workload, and rest state.
- Field positions and fielding restrictions.
- Ball identity, age, condition, shine state, damage, and replacement history.
- Pitch state, wear map, moisture, hardness, grass, roughness, and local impact history.
- Ground geometry and boundary polygon.
- Weather and atmosphere.
- Time, day, session, scheduled interruptions, and match clock.
- Current tactics, plan queues, and remaining plan validity.
- Fatigue, injury state, confidence, and other configured player state.
- Random state or deterministic event keys.
- Event log and replay checkpoints.

All state changes should pass through validated domain operations. UI components must not mutate the score or wicket count directly.

## 6.2 Player entity

Each player should have a stable ID, generated name, age, handedness, role, height/reach profile if relevant, fitness, skills, traits, tendencies, and career history.

Skill attributes should have documented meanings and calibrated scales. Avoid attributes that duplicate each other without clear effects.

Suggested categories:

**Batting**
- Technique against pace.
- Technique against spin.
- Front-foot play.
- Back-foot play.
- Defence.
- Driving.
- Cutting and pulling.
- Sweeping.
- Lofted hitting.
- Bat control.
- Timing.
- Power.
- Running between wickets.
- Judgement outside off stump.
- Decision quality under pressure.
- Adaptation and shot repertoire.

**Bowling**
- Release pace.
- Accuracy and consistency.
- Swing control.
- Seam control.
- Spin rate and spin control.
- Bounce control.
- Yorkers.
- Slower balls.
- Cutters.
- Bouncer execution.
- Length variation.
- Deception.
- Tactical discipline.
- Stamina and repeatability.

**Fielding**
- Reaction time.
- Acceleration and top speed.
- Agility.
- Catching.
- Ground fielding.
- Throwing velocity.
- Throwing accuracy.
- Anticipation.
- Wicketkeeping glove work and footwork where applicable.

**Mental and physical**
- Temperament.
- Concentration.
- Pressure response.
- Risk tolerance.
- Tactical intelligence.
- Adaptability.
- Fitness.
- Fatigue resistance.
- Recovery.
- Injury susceptibility.
- Confidence and current form, modelled carefully.

A high-level attribute must not act as an unexplained universal multiplier. It should influence identifiable model parameters.

## 6.3 Player tendencies and traits

Traits represent persistent behavioural tendencies, not magic bonuses. Examples:

- Prefers scoring square of the wicket.
- Strong against full pace but weaker against short balls.
- Uses feet against spin.
- Tends to drive on the up.
- Defends well early in an innings.
- Changes scoring approach after reaching a milestone.
- Prefers a particular bowling variation under pressure.
- Struggles with repeated changes of pace.
- Excellent at converting singles into twos.

Tendencies can be discovered through scouting and match data. The engine must distinguish a tendency from a guaranteed action.

## 6.4 Fatigue, confidence, form, and injury

These systems must be separate:

- **Fatigue:** A short-term state affected by workload and recovery.
- **Confidence:** A bounded, contextual state that may affect selected decisions or execution variance.
- **Form:** A recent-performance estimate with uncertainty and regression to the player's baseline.
- **Injury:** A state with explicit effects, recovery, and risk.
- **Age and development:** Long-term career attributes and progression.

Do not double-count the same effect in several overlapping attributes. For example, fatigue should not independently reduce pace, accuracy, reaction time, and stamina through several unrelated multipliers unless each represents a distinct mechanism.

---

# 7. Bowling Tactics and Delivery Execution

## 7.1 Tactical delivery specification

A bowling action should be a structured intent, not a single enum.

Possible parameters:

- Delivery family: stock pace, outswinger, inswinger, seam-up, cutter, slower ball, yorker, bouncer, off-break, leg-break, googly, doosra or other configured variations.
- Intended line: a target corridor relative to the striker's stumps and stance.
- Intended length: yorker, full, good, short-of-good, short, or a continuous target coordinate.
- Intended pace or pace band.
- Intended movement and variation.
- Seam orientation or spin direction where applicable.
- Flight and trajectory intent for spin bowling.
- Risk tolerance for execution error.
- Tactical objective: attack stumps, induce drive, target pads, force a pull, deny room, defend a boundary, set up a dismissal, or other explainable plan.
- Plan sequence index and conditions for continuing or abandoning the plan.

The tactical UI should allow both novice presets and advanced parameter control.

## 7.2 Intent versus actual delivery

The actual delivery is generated by an execution model.

Conceptually:

`actual_delivery = execute(intended_delivery, player_skill, fatigue, pressure, conditions, random_state)`

The output includes actual release velocity, release position, line, length tendency, seam/spin parameters, and movement-control error.

The model should support:

- Skill-dependent bias and variance.
- Repeatability across a spell.
- Fatigue-related changes.
- Pressure-dependent effects where empirically justified.
- Different error distributions for different delivery types.
- Correlations between control variables.
- Rare extreme errors without making them commonplace.
- Learning and adaptation in career progression.

Do not use independent uniform noise for every variable. Use calibrated distributions that can express consistent bowler tendencies, correlated errors, and different levels of repeatability.

## 7.3 Pace bowling

Support stock deliveries and variations including:

- Seam-up fast bowling.
- Conventional swing.
- Inswing and outswing.
- Reverse swing under appropriate modelled conditions.
- Cutters.
- Slower balls.
- Off-cutters and leg-cutters.
- Yorkers and wide yorkers.
- Full balls and half-volleys.
- Good-length deliveries.
- Short-of-a-length balls.
- Bouncers.
- Cross-seam deliveries.
- Knuckle-ball or other variations if the content model supports them.

A variation is not merely a label that changes dismissal odds. It modifies the physical and perceptual parameters of the delivery, with execution error and batter recognition affecting the outcome.

## 7.4 Spin bowling

Support configurable spin types and variations:

- Off-break and leg-break.
- Googly and other wrist-spin variations.
- Arm ball.
- Top-spinner.
- Slider.
- Flipper.
- Flight, loop, dip, drift, and changes in pace.
- Bounce and turn interactions with the pitch.
- Release accuracy and spin control.
- Batter footwork and ability to use the crease.

The simulation should distinguish turn off the pitch from drift in flight and from a batter's perception or reading error.

## 7.5 Bowling plans

A bowling plan can define:

- A sequence of intended deliveries.
- Target batter or batter type.
- Field configuration per delivery or plan segment.
- Plan duration.
- Conditions for switching tactics.
- Risk limits.
- Adaptation triggers based on scoring zones, false shots, movement, and batter behaviour.

The plan must be interruptible. The captain can alter it when a batter changes approach, a bowler tires, the ball changes, or conditions shift.

## 7.6 Bowling change and workload

The game must track:

- Legal over quotas.
- Spell length.
- Rest and recovery.
- Fatigue.
- Match phase.
- Matchups against each batter.
- Remaining overs in limited-overs formats.
- Test-match workload across sessions and days.
- Injury risk, if enabled.

Tactical recommendations may be offered, but the human player retains control unless an automation option is explicitly enabled.

---

# 8. Batting Tactics, Perception, and Execution

## 8.1 Batter intent

Batting intent includes:

- Aggression level.
- Risk tolerance.
- Preferred scoring zones.
- Boundary intent.
- Strike rotation priority.
- Shot-selection policy.
- Defensive conservatism.
- Use of feet against spin.
- Playing with or against the turn.
- Back-foot versus front-foot preference.
- Lofted-shot tolerance.
- Leave policy.
- Running aggressiveness.
- Response to field placement.
- Situation-specific objectives.

An aggression control must affect the policy, not directly add runs.

## 8.2 Shot repertoire

Support a sufficiently broad set of cricket shots, with variants where appropriate:

- Forward defence.
- Back-foot defence.
- Straight drive.
- Cover drive.
- On drive and flick.
- Cut and late cut.
- Pull and hook.
- Sweep, slog sweep, and reverse sweep.
- Paddle and fine deflection.
- Lofted drives.
- Lofted shots over infield or boundary regions.
- Ramp and scoop variants.
- Improvised shots where the batter's skill and context justify them.
- Leaves and evasive responses.
- Misses and defensive contacts.

Shot availability depends on player capability, stance, ball trajectory, and the selected simulation model.

## 8.3 Perception and decision

The batter does not have perfect access to the actual delivery state. A perception model estimates the ball's likely line, length, pace, movement, and bounce from observable cues.

Decision quality depends on:

- Batter skill and experience.
- Delivery speed and movement.
- Available reaction time.
- Concealment and deception.
- Familiarity with the bowler.
- Fatigue and concentration.
- Match pressure.
- Tactical intent.
- Field setting.
- Previous deliveries and observed patterns.

The system must distinguish the true simulated ball from the batter's estimated ball. This enables realistic misreads without arbitrary outcome penalties.

## 8.4 Shot execution and contact

Shot execution should produce parameters such as:

- Foot placement.
- Bat swing timing.
- Bat path.
- Bat angle.
- Contact point.
- Balance and body position.
- Contact quality.
- Intended direction.
- Launch angle.
- Bat speed and effective impact.
- Control error.

The resulting contact may be clean, mistimed, edged, gloved, missed, or otherwise resolved according to geometry and the contact model.

The result must not be decided before contact. A shot selection can be tactically correct but poorly executed, and a risky shot can occasionally succeed.

## 8.5 Batting against spin

Specific tactical decisions should include:

- Play with the turn or against it.
- Use the crease.
- Advance down the pitch.
- Sweep or reverse sweep.
- Defend with bat and pad.
- Attack flighted deliveries.
- Respect a well-executed variation.
- Choose scoring zones that exploit the field.
- Adjust to rough patches and footmarks.

The outcome depends on actual turn, bounce, flight, the batter's read, footwork, and shot execution.

## 8.6 Strike rotation and running

Model:

- Batter running speed and acceleration.
- Initial response time.
- Turning and deceleration.
- Communication and hesitation.
- Partner compatibility and awareness.
- Ball distance from the fielders.
- Fielder collection time.
- Throw speed and accuracy.
- Wicketkeeper involvement.
- Risk tolerance and match context.
- Run-out adjudication at the appropriate moment.

A run should be evaluated as a race between the runners, ball recovery, throw, and wicket-breaking event. It must not be reduced to a single independent probability detached from the trajectory.

---

# 9. Ball Flight and Physics Model

## 9.1 Philosophy

Use a hybrid, physics-informed model. Simulate geometry and major forces where they materially affect tactics. Use calibrated stochastic models for human variability, uncertain perception, and fine-grained effects that would be prohibitively expensive or unsupported by available data.

Do not claim scientific exactness where the model is an approximation.

## 9.2 Coordinate system

Define and document a canonical coordinate system:

- Ground plane uses two axes.
- Height is the vertical axis.
- Pitch endpoints, popping creases, stumps, batter stance, and bowler release are represented in consistent world coordinates.
- Ground dimensions use SI units internally.
- UI units and labels are conversions only.
- Left-handed and right-handed players are represented through stance and geometry transforms, not duplicate rule logic.
- Ground geometry is represented as a validated polygon or suitable boundary representation.

All coordinate transforms must be tested.

## 9.3 Flight state

A ball-flight state may include:

- Position.
- Velocity.
- Spin vector.
- Orientation/seam state where modelled.
- Mass and effective aerodynamic properties.
- Ball condition.
- Atmospheric state.
- Time since release.
- Collision history.

A basic trajectory integrator may use:

`m * dv/dt = gravity + aerodynamic_drag + aerodynamic_lift + other_modelled_forces`

The force terms must have documented units, signs, assumptions, and limits. Integration method and time step should be selected based on stability, accuracy, and performance.

## 9.4 Drag, swing, and spin

Model at an appropriate level:

- Gravity.
- Air resistance dependent on relative velocity and drag parameters.
- Lateral movement influenced by seam, airflow, ball condition, and speed.
- Spin-related lift or drift where justified by the selected model.
- Atmospheric effects through air density and wind.
- Variation in release and seam orientation.

Do not use a simple scripted left/right curve that ignores velocity and conditions. If a simplified movement model is used, document it and calibrate its response.

## 9.5 Bounce and pitch interaction

At impact with the pitch, compute or approximate:

- Incoming velocity.
- Surface normal and local properties.
- Normal restitution.
- Tangential friction.
- Seam-related deviation.
- Spin interaction.
- Energy loss.
- Resulting launch velocity and spin.
- Local pitch wear update.

The pitch may be spatially heterogeneous. Different regions can have different hardness, grass, moisture, roughness, and wear.

## 9.6 Bat-ball collision

Contact resolution should use the incoming ball state and bat-swing parameters to determine:

- Contact or miss.
- Outgoing velocity.
- Launch direction.
- Spin after contact.
- Contact quality.
- Edge or glancing-contact outcomes.
- Ball behaviour after contact.

The model may use a simplified collision response plus calibrated error distributions. It must be consistent with shot intent, timing, bat angle, and the incoming ball.

## 9.7 Ground and boundary interaction

Support:

- Ground bounce and rolling.
- Friction and deceleration.
- Boundary ropes and boundary geometry.
- Ball crossing the boundary in the air or after contact with the ground.
- Fielder contact before or after boundary crossing.
- Overthrows and deflections.
- Boundary cushion interactions only to the degree required by the rules and presentation.

The rules engine, not the renderer, adjudicates boundary runs.

## 9.8 Numerical stability

- Use a consistent integration strategy.
- Detect collisions robustly.
- Avoid tunnelling through thin geometry.
- Use tolerances in documented units.
- Ensure deterministic calculations across supported platforms where competitive requirements demand it.
- Test edge cases near stumps, bat edges, ropes, and fielder reach boundaries.
- Record simulation-model versions in replays.
- Avoid hidden dependence on frame rate.

---

# 10. Pitch, Ball, Weather, and Stadium Conditions

## 10.1 Pitch profile

Each pitch should define:

- Base hardness.
- Grass coverage.
- Moisture.
- Surface roughness.
- Bounce characteristics.
- Pace off the surface.
- Friction.
- Seam response.
- Spin response.
- Wear susceptibility.
- Local variation.
- Drainage and recovery behaviour where relevant.

The pitch profile must influence the ball through defined mechanics rather than an unexplained match-wide multiplier.

## 10.2 Pitch wear and deterioration

Track local pitch impacts. Each legal delivery can affect the relevant region based on:

- Landing coordinates.
- Delivery type and impact properties.
- Bowler footfall, if modelled.
- Existing surface condition.
- Soil/surface profile.
- Weather and moisture.
- Match duration and usage.

The model can evolve local roughness, compaction, moisture, and related properties. Changes must be bounded and physically plausible.

In Test cricket, deterioration must persist across sessions and days. The same pitch state must be used when the match is saved and resumed.

## 10.3 Ball state

Track:

- Ball age by applicable definition.
- Legal deliveries and use.
- Condition and wear.
- Shine on each side or an abstracted equivalent.
- Seam condition.
- Damage.
- Replacement reason and timing.
- Whether a new ball is available under the ruleset.

Ball condition should influence swing and other relevant behaviours through documented parameters. The engine should not automatically award reverse swing merely because the ball has reached a specified age.

## 10.4 Weather and atmosphere

Support:

- Wind speed and direction.
- Temperature.
- Humidity.
- Atmospheric pressure or derived air density if relevant.
- Cloud cover.
- Rain intensity and duration.
- Ground moisture.
- Drying and drainage.
- Visibility and light conditions where rules require.
- Forecast uncertainty.
- Scheduled and unscheduled interruptions.

Wind must be defined relative to the ground and transformed into relative airflow for the moving ball. Weather can affect player stamina or play availability only through documented rules and models.

## 10.5 Stadium and boundary geometry

A ground should be a full geometric configuration, not a single boundary-size number.

Support:

- Pitch orientation.
- Boundary polygon.
- Straight, square, and asymmetric distances.
- Boundary irregularity.
- Rope position and playing-area geometry.
- Elevation or slope if supported.
- Outfield friction and grass properties.
- Surface hardness and bounce.
- Local fielding regions.
- Sight-screen and fixed obstacles only where gameplay-relevant.
- Ground-specific weather exposure if modelled.
- Pitch-strip profiles.

The engine must evaluate the actual ball trajectory against the ground geometry. Boundary distance by angle should be queryable for tactics and analytics.

## 10.6 Ground authoring and validation

Ground definitions must be versioned and validated for:

- Valid polygons.
- Correct pitch placement and orientation.
- Boundary distance consistency.
- Crease and wicket placement.
- Fielder spawn locations.
- Collision geometry.
- Outfield and pitch material maps.
- Visual-to-simulation coordinate alignment.

A ground editor or developer tool should make it possible to inspect geometry and run automated validation before a ground is included in the game.

---

# 11. Fielding, Catching, and Dismissals

## 11.1 Field placement

Allow fielders to be positioned individually on a top-down ground map.

The field editor must understand:

- Legal fielding restrictions by ruleset and match phase.
- Wicketkeeper and bowler roles.
- Minimum or maximum positional restrictions where applicable.
- Catching positions.
- Boundary protection.
- Close-in catching fields.
- Run-saving positions.
- Batter handedness and scoring patterns.
- Saved field presets.
- Quick tactical changes.
- Automatic warnings when a field violates the selected ruleset.

A legal field is a rules-engine concept. The UI can preview legality but must not be the sole enforcement layer.

## 11.2 Fielder movement

The fielder response should depend on:

- Initial position.
- Reaction time.
- Anticipation.
- Ball trajectory.
- Acceleration and speed.
- Agility.
- Reach.
- Ground conditions.
- Fatigue.
- Decision quality.
- Communication and coordination.

Fielders may misjudge the ball, choose a poor route, or fail to reach it. These failures should arise from attributes, uncertainty, and geometry.

## 11.3 Catching

For aerial shots, compute or approximate:

- Ball trajectory and landing/interception region.
- Fielder movement and arrival time.
- Reach and catchable height.
- Catch difficulty.
- Body position and balance.
- Reaction and catching skill.
- Boundary proximity and legal catch conditions.
- Ball deflections and contact history where relevant.

A catch should not be resolved solely from the batter's shot category. The same trajectory can be caught by one fielder and missed by another depending on position, attributes, and execution.

## 11.4 Ground fielding

Model:

- Ball travel and deceleration.
- Fielder pursuit.
- Pickup position and time.
- Clean pickup versus fumble.
- Deflections.
- Throw preparation.
- Boundary prevention.
- Overthrow potential.
- Throw destination and accuracy.

## 11.5 Wicketkeeping

Support relevant wicketkeeper attributes and mechanics:

- Glove skill.
- Footwork.
- Reaction.
- Stumping.
- Take from pace and spin.
- Standing up or back to the stumps.
- Bye prevention.
- Misfields and deflections.
- Throwing to the stumps.

## 11.6 Dismissal adjudication

The rules engine must evaluate whether the observed event meets the legal conditions for each dismissal. For example, a catch requires appropriate contact and legal catch completion; a run-out requires the batter to be out of their ground when the wicket is fairly broken; an LBW decision depends on the applicable law and the simulated path and contact state.

Do not approximate all dismissals with a common wicket-probability roll.

---

# 12. Field Geometry, Tactics, and Matchups

The game should offer both manual tactical control and intelligent recommendations.

## 12.1 Field objectives

A field can be designed to:

- Protect boundaries.
- Force singles.
- Invite a particular shot.
- Support a planned dismissal.
- Protect a known scoring zone.
- Attack a batter's weakness.
- Support a bowler's stock delivery.
- Exploit wind or ground geometry.
- Reduce risk during a particular phase.

The game should show trade-offs. Moving a fielder into a catching position creates space elsewhere.

## 12.2 Matchup analysis

Evaluate matchups using:

- Batter handedness.
- Batter skills and tendencies.
- Bowler type and variations.
- Historical performance with uncertainty.
- Pitch response.
- Field configuration.
- Match phase.
- Fatigue and pressure.
- Delivery execution distributions.

Do not infer a reliable matchup from tiny sample sizes. Show sample size and uncertainty.

## 12.3 Tactical plan evaluation

Estimate the expected value of a plan over a relevant horizon. Depending on format, this can include:

- Expected runs.
- Wicket probability.
- Boundary probability.
- Dot-ball probability.
- Required run-rate effect.
- Remaining resources.
- Bowler workload.
- Long-term match-win probability.

A plan should not be considered good merely because it minimizes runs per ball. In a chase, it may need to create wickets or boundaries; in Test cricket, time and draw probability may matter more.

---

# 13. Opponent AI

## 13.1 AI design principles

- Use the same underlying engine and rules as human players.
- Do not grant hidden accuracy or outcome bonuses.
- Make decisions from information available to the AI's in-world role.
- Keep the AI's knowledge distinct from the engine's true hidden state.
- Adapt to observed behaviour without instant omniscience.
- Provide multiple difficulty levels through decision quality, search budget, and information limits, not by changing physics unfairly.
- Make decisions explainable enough for post-match analysis.
- Ensure a competent AI remains fallible and can be outplayed.

## 13.2 AI roles

The AI should contain separate decision roles:

1. **Captain:** Sets strategic objectives, field, bowling changes, and resource allocation.
2. **Bowler planner:** Selects delivery plans suited to the batter, field, and conditions.
3. **Batter:** Selects batting intent and individual response policies.
4. **Running coordinator:** Chooses whether to attempt runs and manages risk between partners.
5. **Team selector:** Chooses a balanced squad based on conditions and competition.
6. **Career manager:** Handles training, rotation, contracts, player development, and squad needs in management modes.

Roles may share a common evaluation framework but should have explicit interfaces and objectives.

## 13.3 Decision-making architecture

Recommended progression:

- Baseline: deterministic rules and heuristic policies.
- Next: expected-value evaluation of candidate tactics.
- Next: search over short delivery sequences and fields.
- Advanced: Monte Carlo rollouts or other planning methods, with controlled compute budgets.
- Optional: learned policy models trained from self-play or generated simulations, evaluated against fixed baselines.

Machine learning is optional and must not replace testable core rules. A learned policy may select actions, but the authoritative match engine still resolves them.

## 13.4 AI perception and memory

The AI should retain appropriate observations:

- Previous deliveries and their outcomes.
- Batter's observed shot choices.
- Apparent weaknesses.
- Bowler execution and fatigue.
- Scoring zones.
- Fielding failures.
- Recent plan success.
- Confidence in inferred tendencies.

Memory must include uncertainty and decay. A batter who played one false shot against spin is not automatically weak against all spin.

## 13.5 Difficulty levels

Difficulty may vary by:

- Tactical evaluation quality.
- Search depth and compute budget.
- Speed of learning opponent tendencies.
- Quality of team selection.
- Risk calibration.
- Quality of long-horizon planning.
- Information quality that is legitimately available in the selected mode.

Do not secretly alter the random seed, increase the opponent's skill, or suppress the player's success when the game wants a dramatic result.

## 13.6 AI evaluation

Evaluate AI through:

- Round-robin tournaments against fixed baselines.
- Self-play.
- Cross-play between policy versions.
- Elo or similar ratings for AI policies.
- Decision quality in scenario suites.
- Exploitability tests.
- Match outcome and tactical statistics.
- Performance under different ground and weather conditions.
- Human playtesting.

A stronger AI should not simply be an AI that always chooses the highest-risk action or knows the actual future random events.

---

# 14. Player and Team Management

## 14.1 Squad construction

Support:

- Squad selection and playing XI.
- Specialist roles.
- Batting depth.
- Pace/spin balance.
- Left/right-handed combinations.
- All-rounders and wicketkeepers.
- Bowling workload.
- Bench depth and substitutes where rules permit.
- Ground and pitch suitability.
- Team chemistry or leadership only if the system has a clear, non-magical effect.

## 14.2 Player development

Training may improve skills over time, subject to:

- Age.
- Existing attributes.
- Training intensity.
- Coaching quality.
- Player potential.
- Fatigue and injury risk.
- Match experience.
- Diminishing returns.
- Natural variation.

Development must not guarantee a fixed improvement every week. Players should have distinct growth patterns and decline profiles.

## 14.3 Career progression and ageing

Long-term modes may include:

- Player emergence and retirement.
- Age-related improvement, stability, and decline.
- Injuries and recovery.
- Form and confidence.
- Career records and milestones.
- Contracts, selection, squad depth, and transfers where applicable.
- Youth development and scouting.
- Team reputation and competition progression.
- Historical records and generated rivalries.

All progression must be driven by versioned simulation and career rules, not manually scripted outcomes.

## 14.4 Team identity

Teams can have tactical identities such as aggressive batting, strong spin attack, elite fielding, or endurance-focused Test cricket. Identity should arise from squad composition and tactical policies, not unexplained team-wide buffs.

---

# 15. Competition Modes

## 15.1 Exhibition match

Fast setup, configurable ground and ruleset, team selection, and a complete match with full simulation tools.

## 15.2 Tournament mode

Support configurable groups, round-robin stages, knockouts, points tables, net run rate or relevant tie-breakers, squad rules, and competition regulations.

## 15.3 Career mode

A long-term management experience involving squad development, selection, player progression, season planning, and competition objectives.

## 15.4 Scenario mode

Prebuilt or user-authored tactical challenges, such as:

- Defend a low total.
- Chase a target with few wickets remaining.
- Bowl a final over with a specific field.
- Survive a difficult session.
- Take wickets on a worn pitch.
- Manage a declaration.
- Defend against a specific batter.
- Play in unusual weather or ground conditions.

Scenarios must define the exact starting state and scoring criteria.

## 15.5 Sandbox mode

Allow players to set conditions, squads, ground geometry, and starting match states. This mode can expose advanced simulation controls that would be inappropriate in ranked play.

## 15.6 Competitive online mode

The architecture should support ranked matches, friendlies, tournaments, and asynchronous challenges.

Competitive design must specify:

- Authoritative simulation ownership.
- Matchmaking and ratings.
- Connection loss and reconnection.
- Time controls.
- Pause and planning rules.
- Replay and dispute investigation.
- Anti-cheat and command validation.
- Version compatibility.
- Disconnect and concession policies.
- Matchmaking regions and accessibility.
- Seasonal rules and rating resets, if any.

Offline and local play must remain useful even if online services are unavailable.

---

# 16. Competitive Integrity and Multiplayer

## 16.1 Deterministic replay

A replay should contain enough information to reconstruct the match:

- Engine and model version.
- Ruleset version.
- Initial state or state checkpoint.
- Player commands and timestamps where relevant.
- Random seed/state or event-key scheme.
- Configuration hashes.
- Event sequence.
- Match result.

For competitive use, do not rely on an untrusted client to report the final score. The server or trusted authoritative process validates commands and resolves the match.

## 16.2 Randomness and fairness

Use a documented random-number generator with independent streams or event-keyed randomness for logically distinct subsystems. This reduces accidental coupling where an unrelated animation or AI operation changes future outcomes.

Randomness must not be manipulated based on whether the player is winning, losing, or reaching a milestone.

## 16.3 Online command validation

Validate:

- Current player turn.
- Legal delivery and field choices.
- Bowler eligibility and quotas.
- Match phase and time limits.
- Fielding restrictions.
- Command schema and bounds.
- Duplicate or stale commands.
- Client version and ruleset compatibility.
- Match state hash and replay continuity.

## 16.4 Anti-cheat

- Server-authoritative outcomes in ranked modes.
- Strict command validation.
- Rate limits and request authentication.
- No trust in client-submitted scores.
- Reproducible replay audits.
- Secure storage of rating changes.
- Detection of impossible or inconsistent command sequences.
- Privacy-respecting enforcement and appeal mechanisms.

Do not add anti-cheat measures that compromise offline modding or accessibility without a clear competitive need. Ranked and sandbox rules can differ explicitly.

---

# 17. User Interface and User Experience

## 17.1 Visual direction

A polished 2D strategy interface:

- Clear top-down cricket ground.
- Readable player markers and fielding zones.
- Pitch map with line and length.
- Ball trajectory animation.
- Compact score and match-state header.
- Strong typography and hierarchy.
- Optional dark and light themes.
- Animated but restrained transitions.
- Clear tactical controls.
- Full accessibility for colour, text, keyboard, and reduced-motion needs.

Avoid overwhelming players with every parameter at once. Advanced mechanics should be available without forcing every player to manage every detail on every ball.

## 17.2 Main match screen

The match screen should contain:

- Score, wickets, overs, target, required rate, and match phase.
- Batter and bowler identity, roles, and relevant attributes.
- Pitch diagram.
- Field layout and movable fielders.
- Bowling controls and plan queue.
- Batting policy controls.
- Delivery history.
- Commentary and event log.
- Quick access to scorecard, wagon wheel, pitch map, and match analysis.
- Pause and speed controls in permitted modes.

Layout should adapt to screen size. Important controls must remain reachable without excessive modal dialogs.

## 17.3 Tactical interaction

Provide three levels of control:

**Quick controls**
- Defensive, balanced, or attacking batting.
- Stock line/length presets.
- Predefined field presets.
- Automatic plan continuation.

**Intermediate controls**
- Select delivery type, target line, length, pace, scoring zones, and risk tolerance.
- Move individual fielders.
- Configure short plans and situational triggers.

**Advanced controls**
- Fine-grained delivery coordinates.
- Custom field placements.
- Detailed batting policies.
- Tactical conditions and plan branching.
- Full analytics and model inspection in supported modes.

Presets must translate into real engine commands. They must not bypass the simulation.

## 17.4 Commentary

Commentary is generated from structured events and the state transition. It may use templates or a language model for variation, but all factual claims must be grounded in the event record.

Commentary must not claim that a delivery swung, an edge occurred, or a fielder made an error unless the simulation recorded that event.

Commentary generation must not influence match outcomes.

## 17.5 Tactical replay

The replay system should show:

- Intended and actual delivery.
- Ball flight and bounce.
- Batter's estimated perception where useful.
- Shot timing and contact point.
- Trajectory and landing position.
- Fielder route and interception window.
- Throw and running timelines.
- Rules adjudication.
- Explanation of decisive variables.

Players should be able to step through a delivery, pause, zoom, and compare relevant events. Counterfactual outcomes must be labelled as hypothetical estimates, not alternate facts about the played match.

## 17.6 Accessibility

Support:

- Keyboard navigation.
- Scalable text.
- Colour-independent information.
- Screen-reader-friendly labels where platform support permits.
- Reduced-motion mode.
- Adjustable animation speed.
- Pause and planning aids in offline modes.
- Configurable complexity.
- Tooltips and a glossary.
- Clear explanation of cricket terminology.
- High-contrast field markers and pitch-map legends.

---

# 18. Analytics and Explainability

## 18.1 Per-delivery event record

Each delivery record should capture, where applicable:

- Match, innings, over, and ball identifiers.
- Pre-delivery state hash.
- Batter, bowler, and fielding configuration.
- Tactical intent and plan identifier.
- Intended delivery parameters.
- Actual delivery parameters.
- Pitch and ball state.
- Weather snapshot.
- Batter perception and decision.
- Shot intent and execution.
- Contact result.
- Trajectory summary.
- Fielding events.
- Running events.
- Dismissal adjudication.
- Runs, extras, legal-ball result, and post-delivery state.
- Random event keys or reproducibility metadata.
- Model version and diagnostics.

Keep event records compact enough for a full match archive. Detailed numerical traces may be stored selectively or in debug builds.

## 18.2 Statistical views

Support:

- Wagon wheels.
- Pitch maps.
- Line-and-length distributions.
- Shot distribution.
- Scoring zones.
- Boundary rates by region.
- Dot-ball and wicket rates.
- Batter versus bowler matchup history.
- Bowling spell performance.
- Fielding opportunities and conversions.
- Running success and run-out risk.
- Performance by phase.
- Player fatigue trends.
- Pitch and ball condition timeline.
- Win-probability estimates with model version and uncertainty.

## 18.3 Explainability

An explanation should answer:

- What did each side intend?
- What actually happened?
- Which factors mattered?
- Which uncertainty or execution error changed the result?
- What did the field or conditions contribute?
- What tactical alternatives were available?

Avoid false certainty. The game can report that a factor contributed to an outcome according to the model, but should not imply perfect real-world causal knowledge.

---

# 19. Calibration and Statistical Validation

## 19.1 Why calibration matters

A physically plausible trajectory does not automatically produce realistic cricket statistics. Conversely, matching aggregate statistics does not prove that the underlying mechanics are coherent.

Calibration must happen at multiple levels:

1. Component behaviour.
2. Delivery distributions.
3. Shot and contact outcomes.
4. Fielding and running.
5. Innings and match distributions.
6. Tactical policy performance.
7. Human playtesting.

## 19.2 Data sources

Potential sources include:

- Publicly available scorecards and ball-by-ball records, subject to their terms.
- Publicly documented Laws of Cricket and competition playing conditions.
- Openly licensed research on ball tracking, swing, spin, biomechanics, and cricket analytics.
- Manually authored test scenarios.
- Synthetic data generated from the simulation.
- Human expert review and playtesting.

Maintain a data provenance registry with source, licence, date accessed, fields used, transformations, known limitations, and permitted use.

Do not scrape restricted data or redistribute datasets without appropriate rights. Do not assume that publicly visible data is automatically licensed for commercial redistribution.

## 19.3 Reference statistics

Track relevant distributions, with appropriate segmentation:

- Runs per over and innings.
- Wickets per innings.
- Extras.
- Dot-ball and boundary rates.
- Strike rate and economy.
- Scoring by phase.
- Batter and bowler skill distributions.
- Outcomes by delivery type.
- Shot direction and fielding outcomes.
- Differences by format, ground size, conditions, and player skill.

Reference statistics vary by era, competition, conditions, and ruleset. Comparisons must be made to reasonably matched samples, not a single universal benchmark.

## 19.4 Validation method

- Define reference cohorts and their limitations.
- Simulate large sample sizes with recorded seeds.
- Compare distributions, not only means.
- Use confidence intervals and appropriate goodness-of-fit metrics.
- Inspect tails, rare outcomes, and impossible events.
- Perform sensitivity analysis.
- Check for exploitable tactics.
- Retain baseline results across engine versions.
- Require documented justification for material calibration changes.

## 19.5 Avoiding false realism

Do not tune the game to match a single desired scoreline. Do not force dramatic endings. Do not guarantee that a star player performs well. Do not manipulate a delivery after the tactical decision to achieve a narrative outcome.

The engine should produce a plausible range of outcomes from its declared inputs.

---

# 20. Testing Strategy

## 20.1 Unit tests

Test each module in isolation:

- Rules adjudication.
- Coordinate transforms.
- Delivery execution distributions.
- Ball trajectory integration.
- Bounce and contact.
- Boundary geometry.
- Fielder movement.
- Catching and throwing.
- Running and run-out timing.
- Fatigue and recovery.
- Pitch wear.
- Ball ageing.
- AI candidate generation.
- Serialization and replay.

## 20.2 Integration tests

Verify complete deliveries across combinations of:

- Right- and left-handed batters.
- Pace and spin.
- Different lines and lengths.
- Different fields.
- Ground geometry.
- New and old balls.
- Fresh and worn pitches.
- Wind conditions.
- Fatigue levels.
- Different match formats.
- Dismissals, extras, and boundary events.

## 20.3 Property-based tests

Generate broad sets of valid and edge-case states. Check invariants such as:

- Valid score transitions.
- No invalid player or end references.
- Valid ball-count progression.
- No out-of-bounds field placements unless permitted by the model.
- Stable serialization and deserialization.
- Legal ruleset transitions.
- Reproducible replays.
- Bounded physical states and no numerical explosions.
- No invalid NaNs or infinities in authoritative state.

## 20.4 Scenario regression suite

Maintain named scenarios such as:

- Perfectly executed yorker.
- Yorker execution error into a full toss.
- Swinging delivery with an outside edge.
- Spin delivery pitching in a rough patch.
- Shot landing just inside the boundary.
- Shot landing just outside the boundary.
- Catch near the rope.
- Ball stopping just short of a fielder.
- Direct-hit run-out.
- Close stumping.
- Wide or no-ball with a possible secondary event.
- Rain-reduced innings.
- New-ball availability in a Test match.
- Declaration and follow-on.
- Match resumed from a saved state.

Each scenario must state its intended invariant and expected event properties, not merely a preferred narrative outcome.

## 20.5 Statistical tests

- Run thousands of innings under fixed configurations.
- Compare distributions to reference ranges.
- Measure variance and tail behaviour.
- Detect changes in skill-to-outcome relationships.
- Check whether tactical choices have measurable effects.
- Detect degenerate strategies.
- Check AI difficulty calibration.
- Monitor performance and memory usage.

## 20.6 Security and robustness tests

For online play and imported content:

- Malformed commands.
- Invalid configurations.
- Out-of-range values.
- Replay tampering.
- Stale or duplicate commands.
- Version mismatch.
- Save-file corruption.
- Resource-exhaustion inputs.
- Invalid custom ground geometry.
- Unsupported ruleset combinations.

---

# 21. Performance and Simulation Throughput

The engine should be fast enough to support:

- Responsive ball-by-ball play.
- Multiple replay speeds.
- Rapid offline match simulation.
- AI search and rollouts.
- Career progression over many matches.
- Large balance experiments.
- Batch statistical calibration.

## 21.1 Performance requirements

Set numeric budgets only after profiling representative workloads. The specification requires:

- No unbounded computation during a single delivery.
- A responsive tactical UI while background analytics run.
- Efficient serialization and replay.
- Reproducible performance benchmarks.
- No dependence on rendering frame rate for match resolution.
- Graceful cancellation of batch simulations.
- Progress and diagnostics for long-running simulations.

Benchmark representative workloads: ordinary match, long Test match, AI search, career season simulation, and batch calibration.

## 21.2 Optimisation principles

- Keep authoritative state compact.
- Avoid unnecessary dynamic allocation in hot loops.
- Use data-oriented structures where profiling justifies them.
- Keep UI rendering separate from simulation updates.
- Cache derived ground geometry.
- Profile before using concurrency.
- Preserve deterministic behaviour when parallelising simulations.
- Use fixed, documented numerical tolerances where necessary.

---

# 22. Save System, Replays, and Modding

## 22.1 Save games

Support:

- Match saves and resume.
- Career saves.
- Versioned schema migration.
- Atomic save writes.
- Validation on load.
- Backup or recovery from interrupted writes.
- Clear error reporting.
- Reproducibility metadata.

## 22.2 Replay format

A replay should identify:

- Engine version.
- Model/configuration versions.
- Ruleset version.
- Initial state.
- Commands.
- Randomness metadata.
- Event log.
- Optional checkpoints.
- Final state hash.

Replay compatibility must be documented. When the engine changes, old replays should either run under their original version or fail clearly with an explanation.

## 22.3 Modding

Plan for supported modding through documented schemas for:

- Fictional players and teams.
- Ground geometry and surface profiles.
- Rulesets where allowed.
- Tactical presets.
- Career scenarios.
- UI themes and permitted assets.
- Commentary packs.

Imported content must be validated. Online ranked play should restrict content that could alter authoritative mechanics or create incompatible rules. Local sandbox mode can be more permissive.

---

# 23. Content, Art, Audio, and Presentation

## 23.1 Art direction

- Original visual identity.
- Readable player markers.
- Distinct pitch and outfield surfaces.
- Clear ball trajectory and landing indicators.
- Optional player silhouettes or stylised 2D sprites.
- Smooth fielding and batting animations.
- Clear distinction between actual events and projected trajectories.
- High information density without clutter.

## 23.2 Animation philosophy

Animations communicate the authoritative simulation; they do not control it.

The engine decides the event timeline. The presentation system visualises that timeline. Changing animation speed or disabling animation must not change the result.

## 23.3 Audio

Potential audio layers:

- Ball impact and bat contact.
- Pitch bounce.
- Catch and fielding sounds.
- Crowd ambience.
- Umpire signals.
- Original commentary and event stingers.
- Weather ambience.

Audio must be original or appropriately licensed. Audio is presentation-only and cannot alter match outcomes.

## 23.4 Fictional content

Provide a robust content generator and editor for:

- Player names and biographies.
- Team identities.
- Grounds.
- Competitions.
- Kits and colours.
- Commentary language.
- Player career history.

Avoid real player likenesses, protected team logos, and official competition branding without appropriate permission.

---

# 24. Monetisation and Product Ethics

The product should be a complete, fair game.

Potential models may be evaluated later:

- Premium one-time purchase.
- Paid expansions with new content.
- Optional cosmetic content.
- Modding and community content.

Do not sell competitive advantages, hidden simulation bonuses, or pay-to-win player attributes in ranked play. Avoid mechanics designed to manipulate spending through deceptive timers or deliberately frustrating progression.

The core simulation must not change based on whether a player has paid.

Any future monetisation model requires a separate product and legal review.

---

# 25. Telemetry, Privacy, and Online Services

Offline play should not require an account.

If online services are included:

- Collect only data necessary for the feature.
- Explain what is collected and why.
- Make optional analytics opt-in where appropriate.
- Avoid collecting unrelated personal data.
- Protect account and match data.
- Provide deletion and retention policies.
- Separate telemetry from authoritative competitive records.
- Do not use private player data to train models without a clearly disclosed and appropriate basis.

The game should be designed to function locally even if analytics or online services are unavailable, except for features inherently requiring connectivity.

---

# 26. Development Process for AI Coding Agents

This project will use AI agents as implementation collaborators, not as autonomous product owners.

## 26.1 Required root AGENTS.md

The repository root must contain instructions covering:

- Product principles and non-goals.
- Module ownership.
- Build and test commands.
- Coding standards.
- Determinism requirements.
- Simulation and rules invariants.
- Data provenance and licensing requirements.
- Documentation requirements.
- Dependency policy.
- Security requirements.
- Acceptance criteria for changes.
- Prohibition on silent scope reductions.
- Prohibition on changing gameplay rules merely to satisfy a test.
- Requirement to report incomplete work and uncertainty.

Scoped `AGENTS.md` files may add instructions for the engine, UI, AI, data, and test directories.

## 26.2 Agent roles

**Architecture/review agent**
- Reviews module boundaries and ADRs.
- Checks whether proposals violate simulation principles.
- Identifies missing invariants and edge cases.
- Does not silently rewrite architecture.

**Simulation agent**
- Implements a defined simulation module.
- Adds tests and model documentation.
- Reports assumptions and limitations.

**Rules agent**
- Implements a ruleset from documented source material.
- Adds explicit scenario and property tests.
- Distinguishes laws from competition-specific regulations.

**AI agent**
- Implements decision policies and evaluation harnesses.
- Measures tactical performance against fixed baselines.
- Does not alter the authoritative outcome engine.

**UI agent**
- Implements presentation and controls against stable engine APIs.
- Does not duplicate authoritative rules in frontend code.
- Ensures accessible interaction and accurate visualisation.

**QA/statistics agent**
- Runs tests, simulation batches, replay comparisons, and exploitability checks.
- Produces evidence rather than unsupported claims.

One designated integration owner controls shared interfaces and merges.

## 26.3 Required task contract

Every implementation task must specify:

1. Objective and user-visible or engineering value.
2. Scope and explicit non-scope.
3. Relevant specification sections.
4. Files or modules expected to change.
5. Public interfaces and data contracts.
6. Invariants.
7. Unit and integration tests.
8. Acceptance criteria.
9. Performance or determinism constraints.
10. Documentation updates.
11. Known assumptions and unresolved questions.

Agents must not mark work complete solely because code compiles. They must report commands run, tests passed, failures, unverified behaviour, and limitations.

## 26.4 Parallel work rules

Parallel implementation is allowed only when interfaces are agreed.

Examples of relatively independent workstreams:

- Ground geometry and editor.
- Ruleset test suite.
- Player data schema and authoring tools.
- Replay viewer.
- Statistical analysis tooling.

High-coupling work such as match-state transitions, delivery resolution, and dismissal adjudication should have a single owner at a time.

## 26.5 Code review requirements

Every substantial change should be reviewed for:

- Correctness.
- Simulation coherence.
- Rule compliance.
- Determinism.
- Test quality.
- Statistical implications.
- Security and input validation.
- Performance.
- Documentation.
- Backward compatibility.

AI-generated code must not be trusted solely because another AI agent approves it. Automated tests, code review, and scenario evidence remain mandatory.

---

# 27. Development Phases for the Full Game

These phases organise delivery. They do not redefine the product as a small MVP or permit permanent omission of the specified systems.

## Phase 1 — Product and architecture foundation

- Finalise architecture decisions.
- Establish repository and agent instructions.
- Define domain types and coordinate conventions.
- Define deterministic randomness.
- Establish event log and replay contract.
- Define ruleset schema.
- Build continuous integration and test harnesses.

**Exit criteria:** Architecture decisions are documented; reproducible engine tests run in CI; state and event contracts are reviewed.

## Phase 2 — Authoritative match and rules engine

- Implement match state.
- Implement innings and over progression.
- Implement scoring, extras, dismissals, and format rules.
- Implement save/load and event log.
- Implement scenario and property tests.

**Exit criteria:** A headless match can run end-to-end, all tested state transitions are valid, and a replay reproduces the same final state.

## Phase 3 — Delivery, pitch, and ball simulation

- Implement coordinate geometry.
- Implement release and execution model.
- Implement ball flight and bounce.
- Implement movement models for pace and spin.
- Implement ball condition and pitch interaction.
- Build visual diagnostics and calibration tools.

**Exit criteria:** Delivery outcomes follow the model, numerical behaviour is stable, and component-level tests pass.

## Phase 4 — Batting and contact

- Implement batter perception.
- Implement tactical intent.
- Implement shot selection.
- Implement execution and contact.
- Implement miss, edge, and contact outcomes.
- Implement running decisions.

**Exit criteria:** Batting decisions are sensitive to ball state, player skills, intent, and field configuration; tests show no shortcut outcome selection.

## Phase 5 — Fielding and complete delivery resolution

- Implement field geometry.
- Implement fielder movement.
- Implement catching and ground fielding.
- Implement throwing, running, and run-outs.
- Integrate boundary adjudication.
- Add complete delivery replays.

**Exit criteria:** The full causal chain resolves correctly across the scenario suite.

## Phase 6 — Tactical interface and presentation

- Implement match screen.
- Implement field editor.
- Implement batting and bowling controls.
- Implement commentary and scorecards.
- Implement replay and analytics views.
- Add accessibility and responsive layout.

**Exit criteria:** A player can operate the game without debug tools and understand the result of a delivery.

## Phase 7 — Opponent AI and tactical depth

- Implement baseline tactical policies.
- Add expected-value evaluation.
- Add plan sequences and conditional responses.
- Add opponent observation and adaptation.
- Add difficulty settings.
- Build AI tournament and exploitability harnesses.

**Exit criteria:** The opponent can complete matches, adapts to observed play, uses legal tactics, and does not rely on hidden bonuses.

## Phase 8 — Full T20 competition experience

- Complete T20 rulesets.
- Add squad selection and tactical presets.
- Add tournaments and scenario modes.
- Calibrate scoring and dismissal distributions.
- Conduct structured playtests.
- Add save/replay workflows.

**Exit criteria:** A stable, complete T20 experience can be played repeatedly, with no known critical rules or progression failures.

## Phase 9 — ODI and Test cricket

- Add ODI-specific rules and target systems.
- Add Test innings, declarations, follow-on, sessions, days, and time management.
- Add persistent pitch wear and ball state.
- Add long-duration saves and resume.
- Add format-specific AI objectives and evaluation.
- Calibrate each format independently.

**Exit criteria:** Each format has dedicated scenario, rules, statistical, and playtesting evidence.

## Phase 10 — Career, player development, and content

- Add player progression and ageing.
- Add squads, selection, training, and injury management.
- Add competition calendars and career records.
- Add ground and content authoring tools.
- Add career simulation benchmarks.

**Exit criteria:** Long-term progression remains coherent, reproducible, and balanced across multiple seasons.

## Phase 11 — Online competitive systems

- Implement authoritative match service.
- Implement matchmaking and ratings.
- Implement time controls and disconnect policy.
- Implement replay verification.
- Implement abuse prevention and security tests.
- Conduct load and failure testing.

**Exit criteria:** Competitive matches are validated by a trusted authority and can be audited from their replay records.

## Phase 12 — Release quality and ongoing operation

- Performance profiling.
- Accessibility audit.
- Security review.
- Compatibility and save migration tests.
- Content and licensing review.
- User documentation.
- Crash reporting with appropriate privacy controls.
- Release and rollback process.
- Post-release balance and regression process.

**Exit criteria:** Release gates are satisfied, known issues are documented, and the team can diagnose and correct regressions.

---

# 28. Full-Game Acceptance Criteria

The game is not considered complete merely because it launches or produces a scorecard.

## 28.1 Simulation correctness

- Match outcomes arise from the declared state and decisions.
- Delivery execution differs from intent according to documented skill and variation models.
- Ball movement responds to relevant physical and environmental inputs.
- Batting response depends on the actual delivery and batter capabilities.
- Fielding outcomes depend on trajectory, position, attributes, and timing.
- Rules adjudication is independent of animation and commentary.
- The engine can replay a match deterministically under its declared compatibility constraints.

## 28.2 Tactical depth

- Bowling plans create different risk/reward profiles.
- Batting policies respond to field placements and match state.
- Field placements involve meaningful trade-offs.
- Conditions can change optimal tactics.
- Player skill differences are observable without becoming deterministic guarantees.
- The AI can adapt to repeated patterns.
- No known single tactic dominates across all conditions and match states.

## 28.3 Format completeness

- T20, ODI, and Test modes each use their correct configured rulesets.
- Test matches persist pitch and ball evolution across days.
- Rain and interruptions follow their configured rules.
- Career and tournament state survives save/load.
- Results, standings, and statistics remain consistent.

## 28.4 Presentation

- Every authoritative event has a correct visual and textual representation.
- Players can inspect important outcomes through replay.
- Commentary does not fabricate events.
- UI controls remain responsive and accessible.
- Animation settings do not alter simulation results.

## 28.5 Competitive integrity

- Ranked results are resolved by the authoritative simulation.
- Commands are validated.
- Replays can be audited.
- No hidden difficulty or narrative outcome manipulation exists.
- Rules and simulation versions are recorded.
- Disconnect and dispute policies are documented.

## 28.6 Quality and maintenance

- CI runs all required tests.
- Critical regressions block release.
- Simulation changes include calibration evidence.
- Data provenance is documented.
- Dependencies and licenses are reviewed.
- Save migrations are tested.
- Known limitations are transparent.

---

# 29. Key Risks and Mitigations

## Risk: The physics becomes too ambitious

**Mitigation:** Use a layered model with explicit approximations. Add complexity only when it improves tactical consequences or measured plausibility. Maintain calibration tools.

## Risk: Aggregate statistics look realistic while the game feels wrong

**Mitigation:** Test causal scenarios, replay trajectories, tactical effects, and human judgement in addition to score distributions.

## Risk: The AI becomes repetitive

**Mitigation:** Evaluate policy diversity, maintain opponent memory with uncertainty, support tactical styles, and run exploitability tests.

## Risk: The AI becomes unfair at high difficulty

**Mitigation:** Increase decision quality or planning budget rather than secretly improving execution or revealing hidden state.

## Risk: The codebase becomes a monolith generated by agents

**Mitigation:** Enforce module ownership, stable interfaces, ADRs, scoped tasks, tests, and integration review.

## Risk: New formats force rewrites

**Mitigation:** Keep laws, competition regulations, innings state, and format-specific strategic objectives configurable and separate.

## Risk: Randomness obscures bugs

**Mitigation:** Use deterministic seeds or event-keyed randomness, replay logs, and regression fixtures.

## Risk: Performance becomes a problem during AI search

**Mitigation:** Benchmark headless simulation early, optimise only measured hotspots, and control search budgets.

## Risk: Copyright or data licensing problems

**Mitigation:** Use original content by default; track data and asset provenance; obtain rights where required.

## Risk: Too many systems delay a playable experience

**Mitigation:** Use phased delivery with complete vertical slices while preserving the full-game architecture. Each phase must produce working, testable functionality.

---

# 30. Open Decisions and Decision Process

The following decisions require deliberate evaluation rather than accidental defaults:

1. Desktop packaging approach and supported operating systems.
2. Exact UI rendering technology after a short technical spike.
3. Final ruleset versions for each competition type.
4. Numerical integration method and precision strategy.
5. The initial reference datasets and licensing constraints.
6. Which physical variables are simulated continuously versus approximated statistically.
7. Online competitive launch scope and hosting model.
8. Whether career mode includes contracts, transfers, finances, and youth academies at launch.
9. Extent of user-created rulesets in online play.
10. Accessibility and localization requirements for launch.
11. Monetisation model.
12. Long-term support for user-created content.

Each decision must have an ADR containing context, options, decision, rationale, trade-offs, implementation consequences, and a reconsideration trigger.

Do not block all work while every decision is unresolved. Decisions that do not affect the current module can remain open with a documented assumption. Decisions that affect foundational data contracts must be resolved before dependent implementation.

---

# 31. Glossary

- **Actual delivery:** The simulated delivery after execution error and physical parameters are applied.
- **Intent:** The tactical action a player tries to perform.
- **Execution error:** The difference between intended and actual action due to skill, variability, and context.
- **Ruleset:** A versioned collection of Laws and competition-specific playing conditions.
- **Authoritative engine:** The component that determines the actual match state and result.
- **Replay:** A record sufficient to reconstruct and inspect a match under the relevant simulation version.
- **Pitch map:** A visual representation of delivery landing locations and related information.
- **Wagon wheel:** A chart showing shot directions and scoring distribution.
- **Calibration:** Adjusting model parameters against documented reference evidence and validation criteria.
- **Determinism:** Reproducing the same result from the same state, commands, versions, and randomness metadata within the declared compatibility scope.
- **Counterfactual:** An estimate of what might have happened under a different decision, not the actual played result.
- **Model version:** An identifier for a particular simulation implementation and its parameters.
- **Tactical policy:** A rule or decision model that selects actions in response to state and observations.
- **Expected value:** An estimate of average outcome under a specified model and policy, not a guarantee for an individual delivery.

---

# 32. Final Product Definition

Cricket Tactics Simulator is a complete, strategy-first cricket game in which players plan and execute cricket through a coherent ball-by-ball simulation. Its identity comes from the interaction of tactics, skill, execution, physics-informed ball behaviour, fielding, ground geometry, environmental conditions, match laws, and adaptive opponents.

The authoritative engine is the source of truth. The UI, commentary, replays, analytics, AI, and online systems all consume or interact with that engine through explicit contracts.

The game should reward cricket understanding, preparation, adaptation, and risk management. It should produce surprising outcomes without arbitrary scripting, challenging opponents without hidden advantages, and deep simulations without requiring photorealistic graphics.

**Definition of success:** A player should be able to explain why a tactical decision worked or failed, make a better decision next time, and trust that the result emerged from a consistent and fair simulation.

---

# Appendix A — First Required Engineering Artifacts

Before broad implementation, create and review these documents:

1. `AGENTS.md` — engineering rules for all coding agents.
2. `docs/engineering/ARCHITECTURE.md` — module ownership and dependency graph.
3. `docs/engineering/DETERMINISM.md` — randomness, replay, and compatibility contract.
4. `docs/engineering/DATA_SCHEMAS.md` — canonical state and event schemas.
5. `docs/simulation/RULES_ENGINE.md` — ruleset model and adjudication contracts.
6. `docs/simulation/PHYSICS_MODELS.md` — equations, approximations, units, and numerical methods.
7. `docs/simulation/PLAYER_MODELS.md` — attributes, execution distributions, perception, and development.
8. `docs/simulation/CALIBRATION.md` — evidence, metrics, and calibration protocol.
9. `docs/ai/OPPONENT_AI.md` — roles, information boundaries, evaluation, and fairness.
10. `docs/testing/TEST_STRATEGY.md` — unit, integration, property, statistical, and replay tests.
11. `docs/testing/ACCEPTANCE_CRITERIA.md` — measurable completion gates.
12. Initial ADRs for language, UI, coordinate system, ruleset representation, randomness, and persistence.

# Appendix B — Non-Negotiable Engineering Invariants

1. The engine, not the UI, owns authoritative match state.
2. Animation and commentary never change match outcomes.
3. Tactical intent does not guarantee execution.
4. A delivery outcome is not selected before its causal events are resolved.
5. AI receives only the information permitted to its role and mode.
6. AI difficulty does not silently change physics or outcome probabilities.
7. Every ruleset is versioned and tested.
8. Every replay identifies the simulation and configuration versions.
9. Every important random decision is reproducible within the documented determinism contract.
10. Every material simulation change requires tests and evidence.
11. Every external dataset and asset has recorded provenance and permitted-use status.
12. No agent may claim completion without reporting test evidence and limitations.
13. The project may be delivered in phases, but a phase is not permission to silently discard the full-game requirements.
14. Unknown behaviour must be documented as unknown rather than represented as scientifically accurate.
15. Competitive integrity takes precedence over dramatic scripted outcomes.
