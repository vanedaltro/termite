## ADDED Requirements

### Requirement: Mixed-script text corpus
The repository SHALL keep a mixed-script corpus of UTF-8 files and a manifest giving, for each line, its grapheme clusters with UTF-8 byte ranges, its cell widths in the default and ambiguous-wide profiles, the per-code-point width sum, the Unicode source of the expected values, and whether real terminals are known to disagree.

#### Scenario: Disagreement is recorded
- GIVEN a corpus entry whose rendering differs between terminals
- WHEN the manifest is read
- THEN the entry SHALL be flagged and SHALL say which terminals differ and how

### Requirement: Corpus consistency check
Continuous integration SHALL check that the corpus files match the manifest, that the byte ranges tile each line, that the widths add up, and that the clusters equal the running ICU's extended grapheme clusters.

#### Scenario: Corpus check
- GIVEN the corpus and `node tests/verify_text_corpus.cjs`
- WHEN a manifest cluster disagrees with its file line or with ICU
- THEN the check SHALL fail and name the entry

### Requirement: Text benchmarks
The benchmark suite SHALL measure laying out ASCII prose, mixed-script corpus text and bidirectional labels, and typing ASCII and CJK text into an editor; the ASCII layout benchmark SHALL be gated by the regression gate.

#### Scenario: ASCII fast path is gated
- GIVEN a change that makes ASCII text layout more than the gate's threshold slower in every round
- WHEN the Performance workflow compares it with the base branch
- THEN the gate SHALL fail
