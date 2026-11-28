## ADDED Requirements

### Requirement: Field validation diagnostics
Text fields SHALL support multiple ordered validators and expose their
failure codes and messages independently of submission.

#### Scenario: Validate and submit a masked field
- GIVEN a masked field has length and range validators
- WHEN its input fails one or more validators
- THEN inspection reports those failures in order and Enter does not submit the invalid value
- AND the rendered field remains masked
- AND valid input can be submitted through the same field
