@alpha6 @A6-02
Feature: Incremental committed-project discovery
  Scenario: Reuse unchanged evidence
    Given a valid checkpoint at an ancestor revision
    When eligible committed files are added and modified
    Then only eligible changed blobs are scanned
    And unchanged valid evidence is reused
    And results agree with a complete bounded scan when coverage is equivalent

  Scenario: Remove stale references
    Given a checkpoint containing a model reference in a committed file
    When the file is deleted or renamed
    Then the old path is no longer reported as current evidence

  Scenario: Detect a committed connector dependency
    Given an existing checkpoint
    When a supported dependency is added to a committed manifest
    Then its integration is detected
    And the connector is only suggested, never activated

  Scenario: Recover from an invalid checkpoint
    Given a corrupt, incompatible or non-ancestor checkpoint
    When incremental discovery is requested
    Then a safe bounded full scan runs or insufficiency is explicitly reported
    And stale references are not presented as current

  Scenario: Preserve privacy and partial coverage
    Given dirty and untracked files and a committed tree exceeding scan limits
    When discovery runs
    Then only eligible committed content is inspected
    And coverage is explicitly partial
    And secrets and arbitrary strings are not exported

  Scenario: Failed checkpoint write
    Given an existing checkpoint and a failed replacement write
    When a scan completes
    Then prior persisted checkpoint data remains intact
