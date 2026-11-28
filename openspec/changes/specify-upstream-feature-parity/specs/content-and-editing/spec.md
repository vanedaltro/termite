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

#### Scenario: Publish validation during editing and focus transitions
- GIVEN a field requests validation diagnostics on edit, blur, and submit
- WHEN it changes value, loses focus, or attempts submission
- THEN each configured trigger reports validity and ordered failures with the field's mount generation
- AND inspecting the value or moving its cursor does not publish a diagnostic event

#### Scenario: Validate whole-field patterns and absolute URLs
- GIVEN fields use a whole-field pattern and an absolute URL validator
- WHEN they receive a partial match, malformed URL, or valid value
- THEN inspection and validation events report the same result
- AND a malformed pattern rejects the proposed view without replacing the mounted field

#### Scenario: Resolve custom validation for a mounted value
- GIVEN a field uses application-defined validators and has a pending value
- WHEN the application reports results for that value's ticket
- THEN accepted results allow submission and rejections include the validator's detail
- AND edits or remounting prevent earlier tickets from validating the current value

### Requirement: Template-based text fields
Text fields SHALL support required and optional character slots,
literal separators, case conversion, and validation of formatted input.

#### Scenario: Edit and submit a formatted field
- GIVEN a field has a template with required slots and separators
- WHEN the user types or pastes raw or formatted text
- THEN separators and slot rules are applied consistently
- AND invalid input leaves the value intact
- AND submission requires every required slot to be filled
