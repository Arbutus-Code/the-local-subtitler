import licenseText from '../LICENSE?raw'
export type LegalPageKey = 'privacy' | 'security' | 'terms' | 'license'

interface LegalSection {
  heading: string
  paragraphs: string[]
}

interface LegalPageDefinition {
  title: string
  summary: string
  updated: string
  sections: LegalSection[]
}

const repositoryUrl = 'https://github.com/Arbutus-Code/the-local-subtitler'
const githubPrivacyUrl = 'https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement'

export const legalPages: Record<LegalPageKey, LegalPageDefinition> = {
  privacy: {
    title: 'Privacy',
    summary: 'What this static application does with subtitle text, what it does not collect, and what the hosting provider may process.',
    updated: '3 December 2026',
    sections: [
      {
        heading: 'Conversion happens in the browser',
        paragraphs: [
          'The Local Subtitler converts subtitle files in the browser. The application does not upload subtitle content to a conversion server because there is no conversion server.',
          'Subtitle files, pasted text, converted output, file names, and conversion reports remain in the browser session unless you copy or download them yourself. Closing or refreshing the tab clears text held by the page.',
        ],
      },
      {
        heading: 'Information the application does not collect',
        paragraphs: [
          'The current version does not use a browser database, account system, analytics script, or advertising script. A service worker caches only the static application files so the tool can reopen offline; it does not store subtitle content, converted output, file names, or conversion reports.',
          'The application code does not set cookies. It does not load third-party fonts, tracking pixels, or runtime CDN resources. Fonts and the WebAssembly conversion file are served with the application. Browser site-data controls can clear the offline application cache.',
        ],
      },
      {
        heading: 'Static hosting',
        paragraphs: [
          'GitHub Pages serves the static files when you first load the site. GitHub may process standard technical information needed to deliver those files, including IP address, browser type, and request time.',
          'That processing is governed by GitHub’s privacy documentation and is outside the control of this project.',
        ],
      },
      {
        heading: 'Inspection and questions',
        paragraphs: [
          'The source code is public. You can inspect the network behavior of the application in browser developer tools, and you can build the static files yourself if you do not want to use the hosted copy.',
          'Questions about privacy can be raised through the project repository. Do not include confidential subtitle text in a public issue.',
        ],
      },
    ],
  },
  security: {
    title: 'Security',
    summary: 'The conversion boundary, browser controls, verification steps, and current limitations.',
    updated: '3 December 2026',
    sections: [
      {
        heading: 'Conversion architecture',
        paragraphs: [
          'The conversion parser is written in Rust and compiled to WebAssembly. The browser interface passes text to that local parser and receives structured output.',
          'There is no server-side API for subtitle conversion.',
        ],
      },
      {
        heading: 'Browser controls',
        paragraphs: [
          'The production application uses a restrictive content security policy. The policy limits scripts, styles, fonts, images, and network connections to the application origin, with an explicit exception that allows WebAssembly evaluation.',
          'It also blocks object embeds and form submission.',
        ],
      },
      {
        heading: 'Dependencies and verification',
        paragraphs: [
          'Dependencies are locked in package manifests. The Rust conversion core uses the quick-xml crate for XML tokenization plus small serialization and HTML-entity support crates; subtitle parsing, normalization, and conversion-report logic remain in this repository. Browser dependencies are limited to the React interface, Vite build tooling, test tooling, and their transitive packages.',
          'Verification currently includes Rust parser tests, WebAssembly boundary tests, TypeScript typechecking, frontend unit tests, fixture conversion tests, and a production browser test that disables network access before converting sample text.',
          'These tests reduce risk, but they do not prove that the software is free of defects.',
        ],
      },
      {
        heading: 'Use limitations',
        paragraphs: [
          'The application processes untrusted text in the browser. Files are limited to 10 MiB before decoding, and conversion input is limited to 16 MiB after decoding. Large inputs are rejected before conversion.',
          'You should use a current browser, avoid untrusted local builds, and handle downloaded output according to your organization’s normal file-handling rules.',
        ],
      },
      {
        heading: 'Reporting a concern',
        paragraphs: [
          'Security concerns can be reported through the project repository. Do not include sensitive subtitle content or unnecessary proof-of-concept data in a public issue.',
        ],
      },
    ],
  },
  license: {
    title: 'License',
    summary: 'The Apache License, Version 2.0, with a plain-language reading before the full text.',
    updated: '3 December 2026',
    sections: [],
  },
  terms: {
    title: 'Terms of use',
    summary: 'The conditions that apply to use of this static website.',
    updated: '3 December 2026',
    sections: [
      {
        heading: 'Scope',
        paragraphs: [
          'These terms apply to use of The Local Subtitler website. The website is published by Arbutus Code.',
          'The project source code is separately available under the Apache License, Version 2.0.',
        ],
      },
      {
        heading: 'The service',
        paragraphs: [
          'The website provides a static browser-based subtitle conversion tool. It is provided without accounts, service-level commitments, or a promise of continued availability.',
        ],
      },
      {
        heading: 'Your content',
        paragraphs: [
          'You are responsible for the files you convert, the legality of your use of those files, and the handling of the converted output.',
          'The project does not review your subtitle content and cannot determine whether you are authorized to use it.',
        ],
      },
      {
        heading: 'Converted output',
        paragraphs: [
          'The converter reports warnings and feature loss when it detects them. You are responsible for checking the output before relying on it.',
          'Subtitle formats do not all carry the same information, so conversion can be lossy even when no warning is produced.',
        ],
      },
      {
        heading: 'Acceptable use',
        paragraphs: [
          'You may not use the website in a way that violates applicable law or attempts to disrupt the static hosting service. Automated use is permitted only if it does not impose unreasonable load on the hosting provider.',
        ],
      },
      {
        heading: 'Warranty and liability',
        paragraphs: [
          'The website is provided “as is” and “as available”, without warranties of any kind.',
          'To the extent permitted by law, Arbutus Code and project contributors are not liable for damages arising from use of the website, inability to use it, converted output, or reliance on conversion reports.',
        ],
      },
      {
        heading: 'Changes and questions',
        paragraphs: [
          'These terms may change as the project changes. The effective version is the version published in the project repository.',
          'Questions about these terms can be raised through the project repository.',
        ],
      },
    ],
  },
}

export function legalPageFromHash(hash: string): LegalPageKey | null {
  const route = hash.replace(/^#\/?/, '').replace(/\/$/, '')
  return route === 'privacy' || route === 'security' || route === 'terms' || route === 'license' ? route : null
}

export function LegalPage({ page }: { page: LegalPageKey }) {
  const definition = legalPages[page]
  if (page === 'license') {
    return <LicensePage definition={definition} />
  }
  return (
    <main className="legal-main">
      <header className="legal-header">
        <div>
          <h1>{definition.title}</h1>
          <p>{definition.summary}</p>
        </div>
        <dl className="legal-facts" aria-label="Document facts">
          <div>
            <dt>Effective</dt>
            <dd>{definition.updated}</dd>
          </div>
          <div>
            <dt>Applies to</dt>
            <dd>the local subtitler</dd>
          </div>
        </dl>
      </header>

      <div className="legal-content">
        {definition.sections.map((section) => (
          <section key={section.heading} aria-labelledby={section.heading.toLowerCase().replaceAll(' ', '-')}> 
            <h2 id={section.heading.toLowerCase().replaceAll(' ', '-')}>{section.heading}</h2>
            {section.paragraphs.map((paragraph) => {
              if (paragraph.includes('GitHub’s privacy documentation')) {
                const [before, after] = paragraph.split('GitHub’s privacy documentation')
                return <p key={paragraph}>{before}<a href={githubPrivacyUrl}>GitHub’s privacy documentation</a>{after}</p>
              }
              if (paragraph.includes('project repository')) {
                const [before, after] = paragraph.split('project repository')
                return <p key={paragraph}>{before}<a href={repositoryUrl}>project repository</a>{after}</p>
              }
              if (paragraph.includes('Apache License, Version 2.0')) {
                const [before, after] = paragraph.split('Apache License, Version 2.0')
                return <p key={paragraph}>{before}<a href="#/license">Apache License, Version 2.0</a>{after}</p>
              }
              return <p key={paragraph}>{paragraph}</p>
            })}
          </section>
        ))}
      </div>
    </main>
  )
}

function LicensePage({ definition }: { definition: LegalPageDefinition }) {
  return (
    <main className="legal-main license-page">
      <header className="legal-header">
        <div>
          <h1>{definition.title}</h1>
          <p>{definition.summary}</p>
        </div>
        <dl className="legal-facts" aria-label="Document facts">
          <div>
            <dt>Effective</dt>
            <dd>{definition.updated}</dd>
          </div>
          <div>
            <dt>Copyright</dt>
            <dd>2026 Arbutus Code</dd>
          </div>
        </dl>
      </header>

      <div className="legal-content license-summary">
        <section aria-labelledby="plain-language-reading">
          <h2 id="plain-language-reading">Plain-language reading</h2>
          <p>The Apache License, Version 2.0, is a permissive open-source license. It allows you to use, copy, modify, and distribute the project, including for commercial purposes, if you follow the license conditions.</p>
          <p>The main conditions are preservation of copyright and license notices, marking changed files, and inclusion of required attribution notices when they are present. The license also includes a patent grant from contributors for the code they contribute.</p>
          <p>The license does not grant permission to use project trademarks. The software is provided without warranties, and contributors limit their liability.</p>
          <p><strong>This summary is not part of the license. The full license text controls.</strong></p>
        </section>
      </div>

      <section className="license-text-block" aria-labelledby="full-license-text">
        <h2 id="full-license-text">Full license text</h2>
        <pre>{licenseText}</pre>
      </section>
    </main>
  )
}
