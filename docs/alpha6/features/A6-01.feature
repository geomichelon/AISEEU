@alpha6 @A6-01
Feature: Connector lifecycle management
  Scenario: Disable without losing history
    Given an authorized admin and an active configured connector with saved evidence
    When the admin explicitly disables the connector
    Then disabled status persists across restart
    And every sync entry point refuses the connector before credential access or network dispatch
    And historical reports remain available to authorized readers
    And the audit omits secrets and raw payloads

  Scenario: Re-enable with explicit validation
    Given an authorized admin and a disabled connector
    When the admin validates and explicitly enables it
    Then it becomes eligible for explicit sync
    And no network operation starts automatically

  Scenario: Unauthorized mutation
    Given a viewer or developer session
    When it attempts to enable, disable or reconfigure a connector
    Then permission is denied before mutation
    And the existing connector state is unchanged

  Scenario: Invalid reconfiguration is atomic
    Given an active connector and a prior approved configuration
    When an authorized admin submits an invalid replacement
    Then prior state and historical evidence are preserved

  Scenario: Scope changes do not relabel history
    Given saved evidence from an approved remote scope
    When the connector is explicitly reconfigured to a different scope
    Then old evidence remains associated with the old scope
    And new sync requires explicit approval

  Scenario: Disable and sync cannot race
    Given a connector with an in-flight sync
    When a disable request arrives
    Then the operation is serialized or safely refused
    And the resulting state is consistent and audited
