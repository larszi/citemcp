# Use cases

CiteMCP is useful wherever an AI answer is only worth something if it is **correct and
based on reliable sources**. You decide which documents count as the source of truth
(current laws, official guidance, peer-reviewed papers, your own policies), and the
assistant answers from them instead of from its training data, with a citation for
every quote so you can check it.
This page shows how to set it up and what to ask, starting with the cases CiteMCP was built for.

**Curate your folder:** the answers can only be as good as the documents. Use
official and current versions, remove superseded drafts, and keep sources you would
cite yourself.

> The **NIS-2** and **KRITIS** examples use real results from a folder of 65 public BSI
> and EU documents (about 1,600 pages). The other examples show the kind of questions
> and answers to expect.

- [Large EU laws](#%EF%B8%8F-large-eu-laws)
- [NIS-2](#%EF%B8%8F-nis-2)
- [KRITIS](#-kritis)
- [Large PDF collections](#-large-pdf-collections)
- [Thesis and coursework](#-thesis-and-coursework)
- [Research literature](#-research-literature)
- [Tips for better results](#tips-for-better-results)

---

## ⚖️ Large EU laws

**Situation:** EU regulations such as the GDPR, the AI Act, DORA or the Cyber
Resilience Act run to hundreds of pages, exist in several languages, and are amended
and accompanied by national implementation laws.

**Setup tip:** put the official PDFs (EUR-Lex) in one folder, ideally in the languages
you work in, plus national implementing acts and guidance:

```text
eu-laws/
├── EU_2016-679_GDPR_DE.pdf
├── EU_2016-679_GDPR_EN.pdf
├── EU_2024-1689_AI-Act_EN.pdf
├── EU_2022-2554_DORA_EN.pdf
└── national/
    └── DE_BSIG_2025.pdf
```

**Ask:**

- *"Where does the AI Act define 'high-risk AI system'? Quote the article."*
- *"What does the GDPR say about the right to erasure, and which exceptions apply?
  Quote the English and German versions."*
- *"Which obligations in DORA concern ICT third-party providers? Cite each one."*

**Why it helps:**

- Answers point to the page and exact text, so you can jump straight to the article in
  the PDF instead of trusting a paraphrase.
- Language detection gives German and English texts their own stemming, and the
  assistant searches with translated terms (e.g. "Löschung" and "erasure").

> CiteMCP does not parse legal structure (articles, paragraphs) yet: citations are by
> file, page and position. The article number is usually part of the quoted text.

---

## 🛡️ NIS-2

**Situation:** your organisation may fall under NIS-2. The material is spread across
the EU directive, the German BSIG, BSI guidance, one-pagers, FAQs and checklists, in
German and English.

**Setup** (real example, 65 PDFs from the BSI and EUR-Lex, indexed in about a minute):

```sh
podman run -d --name nis2 -p 127.0.0.1:8090:8090 \
  -v ~/Documents/eu-docs:/data:ro -v nis2-index:/index citemcp
```

**Real questions and answers** (search results from that folder):

**1. "Who has to report what to the BSI?"**
Queries: `Meldepflicht Sicherheitsvorfall`, `incident reporting obligation`,
`erhebliche Sicherheitsvorfälle melden`

| Source | Page | Quote |
|---|---|---|
| `BSI_nis-2-meldepflicht-onepager.pdf` | 1 | „Besonders wichtige" und „wichtige Einrichtungen" müssen dem BSI erhebliche Sicherheitsvorfälle melden … |
| `BSI_nis-2-incident-response-onepager.pdf` | 1 | … müssen gemäß § 30 Absatz 2 Satz 1 Nummer 2 BSIG Konzepte und Maßnahmen … |

**2. "What does management have to know, and are they liable?"**
Queries: `Geschäftsleitung`, `Haftung`, `management liability`, `Schulung`

| Source | Page | Quote |
|---|---|---|
| `BSI_nis-2-curriculum-geschaeftsleitungsschulung.pdf` | 13 | Haftung und Delegationsgrenzen … Cybersicherheit ist Leitungsaufgabe, operative Umsetzung kann delegiert werden, Verantwortung und Überwachungspflicht … |
| `BSI_nis-2-geschaeftsleitungsschulung.pdf` | 13 | Geschäftsleitungen SOLLEN wissen, dass die Risikomanagementmaßnahmen Störungen der Verfügbarkeit, Integrität und Vertraulichkeit vermeiden … |

**3. "What are the risk management measures?"**
Queries: `Risikomanagementmaßnahmen`, `risk management measures`, `§ 30`

| Source | Page | Quote |
|---|---|---|
| `BSI_nis-2-onepager-risikomgmt.pdf` | 1 | Risikomanagementmaßnahmen sollen dazu dienen, Störungen der Verfügbarkeit, Integrität und Vertraulichkeit von informationstechnischen Systemen … |

**4. The same topic in the directive and the national law**
Queries: `registration`, `Registrierung`, `registrieren`

| Source | Page |
|---|---|
| `EU_2022-2555_NIS2-Directive_EN.pdf` | 22 |
| `DE_BSIG_2025.pdf` | 38 |
| `BSI_nis2-beteiligungs-ws_ergebnisse.pdf` | 5 |

One search finds the EU directive, the German implementation and BSI material side by
side — in two languages.

**Good for:** gap analyses, preparing management training, answering auditor questions
with sources, and building an internal FAQ where every answer links to the guidance.

> Quoted text is a starting point, not legal advice. Check the current version of each
> document and involve your legal or compliance team.

---

## 🏭 KRITIS

**Situation:** operators of critical infrastructure (energy, water, health, food, IT and
telecoms, transport, finance) in Germany must prove their IT security to the BSI every
two years. The rules are spread over the BSIG, the BSI-KritisV with its thresholds per
sector, the KRITIS-Dachgesetz, orientation guides (e.g. for attack detection) and
sector-specific security standards (B3S).

**Setup:** the same folder as for NIS-2 works; it already contains `DE_BSI-KritisV.pdf`,
`DE_KRITIS-DachG.pdf` and the BSI guidance.

**Real questions and answers:**

**1. "Are we a KRITIS operator? What are the thresholds?"**
Queries: `Schwellenwert`, `kritische Dienstleistung`, `Anlagenkategorie`

| Source | Page | Quote |
|---|---|---|
| `DE_BSI-KritisV.pdf` | 15 | Der für die Anlagenkategorien des Teils 3 genannte Schwellenwert (Lebensmittel außer Getränke) ist unter Annahme einer durchschnittlichen Produktionsmenge … |
| `DE_BSI-KritisV.pdf` | 19 | Der für die Anlagenkategorien des Teils 3 Nummer 1.1 und 1.2 genannte Schwellenwert ergibt sich aus § 185 Absatz 1 Satz 1 des Telekommunikationsgesetzes … |
| `BSI_oh-b3s.pdf` | 32 | Kritische Dienstleistungen sind für die Bevölkerung wichtige, teils lebenswichtige Güter und Dienstleistungen … |

**2. "What do we have to submit as proof under § 8a BSIG?"**
Queries: `KRITIS Betreiber Nachweis`, `Nachweis § 8a`, `Prüfung Nachweiserbringung`

| Source | Page | Quote |
|---|---|---|
| `BSI_oh-sza.pdf` | 16 | Nach dem BSIG regulierte Betreiber müssen dem BSI alle zwei Jahre ihre Nachweise gemäß § 8a Absatz … |
| `BSI_anforderungen_gain_1.pdf` | 10 | Vorlagen für Bestandteile eines Nachweises nach § 8a Absatz 3 BSIG … |
| `BSI_sdt-1-geltungsbereich.pdf` | 1 | Erfahrungen aus den Nachweisen gemäß § 8a Absatz 3 BSIG – Hilfestellung und Beispiel zur Dokumentation des Geltungsbereiches … |

**3. "What is required for attack detection systems (SzA)?"**
Queries: `Systeme zur Angriffserkennung`, `SzA`, `Angriffserkennung`

| Source | Page | Quote |
|---|---|---|
| `BSI_nachweisdokument-p.pdf` | 5 | Umsetzungsgrad 1: SzA sind geplant · Umsetzungsgrad 2: SzA sind gesteuert, aber noch nicht alle MUSS-Anforderungen der OH SzA erfüllt … |
| `BSI_oh-sza.pdf` | 6 | Der Nachweis des ordnungsgemäßen Einsatzes der Systeme zur Angriffserkennung ist ebenfalls gegenüber dem BSI vorzulegen … |

**Good for:** checking whether a site crosses a threshold, preparing the § 8a audit
evidence, mapping B3S and SzA requirements to your own measures, and seeing how the
KRITIS rules relate to the new NIS-2 obligations — all with page-exact sources an
auditor can follow.

> Thresholds and obligations change with new versions of the KritisV and the NIS-2
> implementation. Keep only current versions in the folder and check with the BSI.

---

## 📦 Large PDF collections

**Situation:** hundreds or thousands of PDFs: a company's policy and contract archive,
technical manuals, tender documents, standards, meeting minutes, or a literature
collection exported from Zotero. Far too much for any chat upload.

**Setup:**

```sh
podman run -d --name archive -p 127.0.0.1:8090:8090 \
  -v /srv/archive:/data:ro -v archive-index:/index citemcp
```

Organise by subfolder (`contracts/2024/`, `manuals/`, `standards/`) so searches can be
narrowed with `path_prefix`. Ask *"What is the index status?"* to follow the first
indexing run.

**Ask:**

- *"Which contracts mention a liability cap? Quote the clause and give file and page."*
- *"Search only `manuals/` for the reset procedure of model X200."*
- *"In which tender documents is ISO 27001 certification required?"*
- *"List all documents that are in the index and which ones failed to index."*

**Why CiteMCP fits large collections:**

- **Indexed once, searched in milliseconds.** The assistant reads only the handful of
  passages that match, no matter how big the folder is.
- **Incremental.** Adding or changing a few files re-indexes only those files.
- **Robust.** Broken, encrypted or unreadable files are marked as failed and listed;
  they never stop the rest of the folder from being indexed.
- **Traceable.** Every answer points to the exact file and page, which matters most when
  nobody can remember which of 3,000 PDFs a statement came from.
- **Private.** Confidential archives stay on your own machine or server.

> Today CiteMCP reads digital PDFs. Scanned documents without a text layer are listed
> but not searchable until OCR lands (see the roadmap).

---

## 🎓 Thesis and coursework

**Situation:** you have 40–200 papers, books and lecture slides for a bachelor's or
master's thesis and need to find what each source says about your topic, with page
numbers for your bibliography.

**Setup:**

```sh
podman run -d --name thesis -p 127.0.0.1:8090:8090 \
  -v ~/Thesis/sources:/data:ro -v thesis-index:/index citemcp
```

**Ask:**

- *"Which of my sources define 'digital sovereignty'? Quote each definition with
  file and page."*
- *"Find passages that criticise the Technology Acceptance Model. Quote them."*
- *"Is the claim 'adoption rose by 40 %' really in Müller 2021? Show me the exact
  passage."*

**What you get:** for each hit, the quoted text plus `file`, `page` and character range.
The assistant can open the surrounding text with `get_chunk` and confirm the quote with
`get_text` before you put it in your thesis.

**Good practice:** read every cited passage yourself and cite the original source, not
the AI. CiteMCP helps you find and check sources; the argument is yours. Follow your
university's rules on AI use.

---

## 🔬 Research literature

**Situation:** a research group keeps a shared folder of papers and wants to answer
"what does the literature say about X?" without losing track of who said what.

**Ask:**

- *"Which papers report results for transformer pruning? List method, dataset and the
  reported numbers, each with a citation."*
- *"Which papers use the term 'catastrophic forgetting' and how do they define it?"*
- *"Compare how the papers in `surveys/` describe the limitations of RAG."*

**Why it helps:**

- Every number and claim in the summary has a page and position behind it, so a
  reviewer can check it in seconds.
- `search` accepts several phrasings at once, so the assistant can search
  "pruning", "sparsification" and "weight removal" in one call.
- Restrict a search to a subfolder with `path_prefix` (e.g. `surveys/`).

---

## Tips for better results

- **Ask for citations explicitly:** *"Quote only from the search results and give
  file and page for each quote."*
- **Ask for several phrasings:** synonyms, abbreviations (NIS-2 / NIS2, DSGVO / GDPR),
  and translations. The tool description already nudges the assistant to do this.
- **Ask it to verify:** *"Check each quote with get_text before answering."*
- **Narrow the scope:** keep separate folders (or containers) per project, or ask the
  assistant to search only a subfolder.
- **Use good PDFs:** digital PDFs give exact positions. Scanned PDFs without a text
  layer are not searchable yet (OCR is on the roadmap).
- **Wait for indexing:** ask *"What is the index status?"* after adding many files.
