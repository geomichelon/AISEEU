@A7-01 @model-discovery
Feature: Extended model discovery from committed configuration
  Scenario: Recognize reviewed structured model configuration
    Given a trusted committed repository with supported explicit provider and model declarations
    When model discovery runs
    Then configured references retain exact identity and committed location
    And configured references are separate from observed activity and catalog listings

  Scenario: Resolve a supported static gateway alias
    Given a committed reviewed LiteLLM configuration declaring one explicit supported target
    When discovery parses the recognized configuration
    Then the alias is represented as a configured routing candidate
    And no effective route or execution is inferred

  Scenario: Preserve ambiguity in gateway routing
    Given a gateway alias with multiple targets, dynamic references or fallback routing
    When discovery runs
    Then ambiguous or unresolved routing is reported
    And no single provider/model identity is invented

  Scenario: Review a private custom model identifier
    Given an owner-reviewed project and revision scoped custom identity mapping
    When model discovery processes the matching reviewed reference
    Then the scoped identity is represented as a reviewed assertion
    And arbitrary unknown strings and unused private mappings are not exported

  Scenario: Preserve modality semantics
    Given supported declarations for image, video, text, audio and embedding models
    When discovery processes reviewed explicit modality metadata
    Then known modalities are labeled with their evidence source
    And models without such evidence retain unknown modality

  Scenario: Reject dangerous or sensitive configuration
    Given committed configuration with unsupported tags or includes and a secret-bearing fixture
    When discovery inspects the repository
    Then no code, import, network or interpolation is executed
    And secrets, raw payloads and unknown arbitrary strings are not emitted
    And unsupported coverage is explicit

  Scenario: Bound malformed or excessive input
    Given malformed, duplicate or oversized configuration
    When discovery runs
    Then it fails safely or reports explicit partial coverage
    And no unvalidated candidate is reported

  Scenario: Invalidate incremental evidence
    Given a valid accepted checkpoint for a committed gateway configuration
    When a declaration changes or its file is deleted in a later committed revision
    Then outdated evidence is invalidated
    And comparable full and incremental results agree

  Scenario: Separate configured, observed and listed evidence
    Given a configured identity with no matching saved runtime activity
    When model correlation runs
    Then the configured reference is not represented as an observed call
    And missing evidence does not establish zero usage or unavailability

  Scenario: Preserve read-only agent and dashboard access
    Given reviewed bounded model discovery evidence
    When authorized dashboard and MCP readers inspect the evidence
    Then provenance and uncertainty are consistent with CLI output
    And no provider is contacted, connector activated or source changed
