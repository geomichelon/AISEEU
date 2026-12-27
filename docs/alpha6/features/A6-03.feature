@alpha6 @A6-03
Feature: Offline AI quality and regression gates
  Scenario: Reject a quality regression
    Given complete equivalent reviewed evaluation workloads
    And candidate success is 88 percent with a 90 percent minimum
    When the policy is evaluated
    Then the gate fails with a quality threshold reason

  Scenario: Pass comparable measurements
    Given complete equivalent reviewed workloads
    And all mandatory thresholds and coverage minima are satisfied
    When the policy is evaluated
    Then the gate passes and returns evidence-scoped metrics

  Scenario: Insufficient comparable measurements
    Given a required metric with missing or insufficient samples
    When no known policy violation exists
    Then the gate reports insufficient evidence
    And missing values are never treated as zero

  Scenario: Non-equivalent or unreviewed workloads
    Given baseline and candidate runs with incompatible test cases
    When the policy is evaluated
    Then input is rejected and no pass is claimed

  Scenario: Fresh-only latency and estimate semantics
    Given cached and unknown-cache evaluations and estimated costs
    When p95 latency and cost gates are evaluated
    Then only eligible fresh latency samples contribute
    And estimates remain separate from production billing

  Scenario: Known failure with other missing evidence
    Given a known violation and another mandatory metric with missing samples
    When the policy is evaluated
    Then the gate fails and reports the missing coverage separately

  Scenario: Invalid numeric or duplicate evidence
    Given an invalid numeric value or duplicate paired test identity
    When evaluation is requested
    Then input is rejected before a gate result can pass
