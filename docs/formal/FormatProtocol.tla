--------------------------- MODULE FormatProtocol ---------------------------
(*
  Asynchronous TLA+ specification of the FlashPulse Drive destructive format
  approval & execution protocol (UI + Single-Use Approval Slot + WorkerCoordinator
  + OS Hot-Plug / Media-Swap Adversary).

  Verify locally with TLC:
    java -XX:+UseParallelGC -cp tla2tools.jar tlc2.TLC -config FormatProtocol.cfg FormatProtocol.tla
*)

EXTENDS Naturals, FiniteSets

CONSTANTS
    ApprovalTTL, \* e.g. 2 (models 60s single-use TTL window)
    MaxTime,     \* e.g. 4 (bounds finite model state space)
    MaxRuns      \* e.g. 2 (bounds WorkerCoordinator run IDs)

VARIABLES
    clock,           \* Monotonic clock in [0..MaxTime]
    approvalSlot,    \* NoApproval or [token, scope, uuid, issuedAt]
    nextToken,       \* Strictly monotonic approval token counter
    usedTokens,      \* Set of tokens that have authorized a run
    replayedWrite,   \* TRUE iff an already-used token ever authorized a run
    activeRunId,     \* WorkerCoordinator monotonic run counter
    isActive,        \* TRUE while a run owns the coordinator slot
    workerRunId,     \* Run ID currently executing
    workerPhase,     \* "Idle" | "Started" | "Reval1" | "Auth" | "Reval2" | "Unmounted" | "Reval3" | "Writing"
    workerUuid,      \* Target media UUID bound at approval confirmation
    mediaPresent,    \* "TargetRemovable" | "SwappedRemovable" | "InternalBoot" | "Absent"
    mediaUuid,       \* Live OS-reported UUID (1 = original approved target, 2 = swapped media, 0 = none)
    formattedMedia   \* Set of <<mediaPresent, mediaUuid>> pairs ever written

vars == <<
    clock, approvalSlot, nextToken, usedTokens, replayedWrite,
    activeRunId, isActive, workerRunId, workerPhase, workerUuid,
    mediaPresent, mediaUuid, formattedMedia
>>

Scopes == {"Quick", "Zero"}
MediaKinds == {"TargetRemovable", "SwappedRemovable", "InternalBoot", "Absent"}
Phases == {"Idle", "Started", "Reval1", "Auth", "Reval2", "Unmounted", "Reval3", "Writing"}
NoApproval == [token |-> 0, scope |-> "None", uuid |-> 0, issuedAt |-> 0]

ValidTargetAttached ==
    /\ mediaPresent = "TargetRemovable"
    /\ mediaUuid = 1

-----------------------------------------------------------------------------

Init ==
    /\ clock = 0
    /\ approvalSlot = NoApproval
    /\ nextToken = 1
    /\ usedTokens = {}
    /\ replayedWrite = FALSE
    /\ activeRunId = 0
    /\ isActive = FALSE
    /\ workerRunId = 0
    /\ workerPhase = "Idle"
    /\ workerUuid = 0
    /\ mediaPresent = "TargetRemovable"
    /\ mediaUuid = 1
    /\ formattedMedia = {}

(* UI prepares a single-use approval only after validating target media identity *)
RequestApproval(scope) ==
    /\ scope \in Scopes
    /\ ValidTargetAttached
    /\ nextToken <= MaxRuns + 2
    /\ approvalSlot' = [
           token    |-> nextToken,
           scope    |-> scope,
           uuid     |-> mediaUuid,
           issuedAt |-> clock
       ]
    /\ nextToken' = nextToken + 1
    /\ UNCHANGED <<
           clock, usedTokens, replayedWrite,
           activeRunId, isActive, workerRunId, workerPhase, workerUuid,
           mediaPresent, mediaUuid, formattedMedia
       >>

(* Valid single-use confirmation: slot.take() consumes ticket atomically before validation *)
StartFormat(scope) ==
    /\ scope \in Scopes
    /\ approvalSlot # NoApproval
    /\ approvalSlot' = NoApproval
    /\ IF /\ approvalSlot.scope = scope
          /\ clock - approvalSlot.issuedAt < ApprovalTTL
          /\ ValidTargetAttached
          /\ mediaUuid = approvalSlot.uuid
          /\ activeRunId < MaxRuns
       THEN
          /\ IF approvalSlot.token \in usedTokens
             THEN replayedWrite' = TRUE
             ELSE replayedWrite' = replayedWrite
          /\ usedTokens' = usedTokens \cup {approvalSlot.token}
          /\ activeRunId' = activeRunId + 1
          /\ isActive' = TRUE
          /\ workerRunId' = activeRunId + 1
          /\ workerPhase' = "Started"
          /\ workerUuid' = approvalSlot.uuid
       ELSE
          /\ UNCHANGED <<
                 usedTokens, replayedWrite,
                 activeRunId, isActive, workerRunId, workerPhase, workerUuid
             >>
    /\ UNCHANGED <<clock, nextToken, mediaPresent, mediaUuid, formattedMedia>>

(* Adversarial replay of any previously used token when slot is empty or holds another ticket *)
ReplayUsedToken(tok) ==
    /\ tok \in usedTokens
    /\ approvalSlot' = NoApproval
    /\ IF /\ approvalSlot # NoApproval
          /\ approvalSlot.token = tok
       THEN replayedWrite' = TRUE
       ELSE UNCHANGED replayedWrite
    /\ UNCHANGED <<
           clock, nextToken, usedTokens,
           activeRunId, isActive, workerRunId, workerPhase, workerUuid,
           mediaPresent, mediaUuid, formattedMedia
       >>

(* Helper: ordered steps abort fail-closed if run is superseded or media identity drifts *)
CanContinueWorker ==
    /\ isActive
    /\ workerRunId = activeRunId
    /\ ValidTargetAttached
    /\ mediaUuid = workerUuid

AbortWorker ==
    /\ isActive' = FALSE
    /\ workerPhase' = "Idle"
    /\ workerUuid' = 0
    /\ UNCHANGED <<
           clock, approvalSlot, nextToken, usedTokens, replayedWrite,
           activeRunId, workerRunId, mediaPresent, mediaUuid, formattedMedia
       >>

StepReval1 ==
    /\ workerPhase = "Started"
    /\ IF CanContinueWorker
       THEN /\ workerPhase' = "Reval1"
            /\ UNCHANGED <<clock, approvalSlot, nextToken, usedTokens, replayedWrite,
                           activeRunId, isActive, workerRunId, workerUuid,
                           mediaPresent, mediaUuid, formattedMedia>>
       ELSE AbortWorker

StepAuthorize ==
    /\ workerPhase = "Reval1"
    /\ IF CanContinueWorker
       THEN /\ workerPhase' = "Auth"
            /\ UNCHANGED <<clock, approvalSlot, nextToken, usedTokens, replayedWrite,
                           activeRunId, isActive, workerRunId, workerUuid,
                           mediaPresent, mediaUuid, formattedMedia>>
       ELSE AbortWorker

StepReval2 ==
    /\ workerPhase = "Auth"
    /\ IF CanContinueWorker
       THEN /\ workerPhase' = "Reval2"
            /\ UNCHANGED <<clock, approvalSlot, nextToken, usedTokens, replayedWrite,
                           activeRunId, isActive, workerRunId, workerUuid,
                           mediaPresent, mediaUuid, formattedMedia>>
       ELSE AbortWorker

StepUnmount ==
    /\ workerPhase = "Reval2"
    /\ IF CanContinueWorker
       THEN /\ workerPhase' = "Unmounted"
            /\ UNCHANGED <<clock, approvalSlot, nextToken, usedTokens, replayedWrite,
                           activeRunId, isActive, workerRunId, workerUuid,
                           mediaPresent, mediaUuid, formattedMedia>>
       ELSE AbortWorker

StepReval3 ==
    /\ workerPhase = "Unmounted"
    /\ IF CanContinueWorker
       THEN /\ workerPhase' = "Reval3"
            /\ UNCHANGED <<clock, approvalSlot, nextToken, usedTokens, replayedWrite,
                           activeRunId, isActive, workerRunId, workerUuid,
                           mediaPresent, mediaUuid, formattedMedia>>
       ELSE AbortWorker

(* Commit destructive write only immediately after StepReval3 with matching media *)
StepWrite ==
    /\ workerPhase = "Reval3"
    /\ IF CanContinueWorker
       THEN /\ workerPhase' = "Writing"
            /\ formattedMedia' = formattedMedia \cup {<<mediaPresent, mediaUuid>>}
            /\ UNCHANGED <<clock, approvalSlot, nextToken, usedTokens, replayedWrite,
                           activeRunId, isActive, workerRunId, workerUuid,
                           mediaPresent, mediaUuid>>
       ELSE AbortWorker

FinishRun ==
    /\ workerPhase = "Writing"
    /\ isActive' = FALSE
    /\ workerPhase' = "Idle"
    /\ workerUuid' = 0
    /\ UNCHANGED <<
           clock, approvalSlot, nextToken, usedTokens, replayedWrite,
           activeRunId, workerRunId, mediaPresent, mediaUuid, formattedMedia
       >>

(* Stale/cancelled worker attempt or user cancellation *)
CancelActiveRun ==
    /\ workerPhase \in {"Started", "Reval1", "Auth", "Reval2", "Unmounted", "Reval3"}
    /\ isActive' = FALSE
    /\ workerPhase' = "Idle"
    /\ workerUuid' = 0
    /\ UNCHANGED <<
           clock, approvalSlot, nextToken, usedTokens, replayedWrite,
           activeRunId, workerRunId, mediaPresent, mediaUuid, formattedMedia
       >>

(* OS hot-plug / swap / internal remap adversary.
   Once unmounted + Reval3 completes on an exclusive device handle, we model exclusive lock held
   until FinishRun returns to Idle (see docs/formal/README.md for kernel-window notes). *)
HotPlugSwap ==
    /\ workerPhase \notin {"Unmounted", "Reval3", "Writing"}
    /\ mediaPresent' = "SwappedRemovable"
    /\ mediaUuid' = 2
    /\ UNCHANGED <<clock, approvalSlot, nextToken, usedTokens, replayedWrite,
                   activeRunId, isActive, workerRunId, workerPhase, workerUuid, formattedMedia>>

HotPlugInternalRemap ==
    /\ workerPhase \notin {"Unmounted", "Reval3", "Writing"}
    /\ mediaPresent' = "InternalBoot"
    /\ mediaUuid' = 0
    /\ UNCHANGED <<clock, approvalSlot, nextToken, usedTokens, replayedWrite,
                   activeRunId, isActive, workerRunId, workerPhase, workerUuid, formattedMedia>>

HotPlugDisconnect ==
    /\ workerPhase \notin {"Unmounted", "Reval3", "Writing"}
    /\ mediaPresent' = "Absent"
    /\ mediaUuid' = 0
    /\ UNCHANGED <<clock, approvalSlot, nextToken, usedTokens, replayedWrite,
                   activeRunId, isActive, workerRunId, workerPhase, workerUuid, formattedMedia>>

HotPlugRestoreTarget ==
    /\ mediaPresent' = "TargetRemovable"
    /\ mediaUuid' = 1
    /\ UNCHANGED <<clock, approvalSlot, nextToken, usedTokens, replayedWrite,
                   activeRunId, isActive, workerRunId, workerPhase, workerUuid, formattedMedia>>

TickClock ==
    /\ clock < MaxTime
    /\ clock' = clock + 1
    /\ UNCHANGED <<approvalSlot, nextToken, usedTokens, replayedWrite,
                   activeRunId, isActive, workerRunId, workerPhase, workerUuid,
                   mediaPresent, mediaUuid, formattedMedia>>

Next ==
    \/ (\E s \in Scopes : RequestApproval(s))
    \/ (\E s \in Scopes : StartFormat(s))
    \/ (\E t \in usedTokens : ReplayUsedToken(t))
    \/ StepReval1
    \/ StepAuthorize
    \/ StepReval2
    \/ StepUnmount
    \/ StepReval3
    \/ StepWrite
    \/ FinishRun
    \/ CancelActiveRun
    \/ HotPlugSwap
    \/ HotPlugInternalRemap
    \/ HotPlugDisconnect
    \/ HotPlugRestoreTarget
    \/ TickClock

Fairness ==
    /\ WF_vars(StepReval1)
    /\ WF_vars(StepAuthorize)
    /\ WF_vars(StepReval2)
    /\ WF_vars(StepUnmount)
    /\ WF_vars(StepReval3)
    /\ WF_vars(StepWrite)
    /\ WF_vars(FinishRun)

Spec == Init /\ [][Next]_vars /\ Fairness

-----------------------------------------------------------------------------
(* Safety Invariants *)

TypeOK ==
    /\ clock \in 0..MaxTime
    /\ nextToken \in 1..(MaxRuns + 3)
    /\ activeRunId \in 0..MaxRuns
    /\ isActive \in BOOLEAN
    /\ workerPhase \in Phases
    /\ mediaPresent \in MediaKinds
    /\ replayedWrite \in BOOLEAN

NoWrongMediaFormatted ==
    \A m \in formattedMedia : m = <<"TargetRemovable", 1>>

NoTokenReplay ==
    replayedWrite = FALSE

NoWriteWithoutConsumedApproval ==
    (workerPhase = "Writing") =>
        /\ isActive
        /\ workerRunId = activeRunId
        /\ workerUuid = 1
        /\ ValidTargetAttached

SingleActiveWriter ==
    (workerPhase # "Idle") => (isActive /\ workerRunId = activeRunId)

=============================================================================
