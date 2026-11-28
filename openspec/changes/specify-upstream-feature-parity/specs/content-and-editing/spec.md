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

### Requirement: Template-based text fields
Text fields SHALL support required and optional character slots,
literal separators, case conversion, and validation of formatted input.

#### Scenario: Edit and submit a formatted field
- GIVEN a field has a template with required slots and separators
- WHEN the user types or pastes raw or formatted text
- THEN separators and slot rules are applied consistently
- AND invalid input leaves the value intact
- AND submission requires every required slot to be filled
