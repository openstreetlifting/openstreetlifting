<script lang="ts">
  import { useI18n } from '#lib/i18n/index.js';
  import { formatLongDate } from '#lib/utils/format.js';
  import Seo from '#lib/components/seo.svelte';
  import { absolute } from '#lib/seo/index.js';
  import { Text, Stack } from '#lib/components/ui/index.js';
  import Message from '#lib/components/ui/message.svelte';

  const i18n = useI18n();

  const linkClass = 'text-secondary underline underline-offset-4 transition-colors hover:text-ink';
</script>

{#snippet email()}<a href="mailto:contact@openstreetlifting.org" class={linkClass}>
    contact@openstreetlifting.org
  </a>{/snippet}

<Seo
  title="Privacy policy"
  description="How OpenStreetlifting handles your data."
  canonical={absolute('/privacy')}
/>

<div class="mx-auto max-w-reading px-gutter py-12 sm:py-16">
  <header class="mb-chapter">
    <Text as="h1" variant="title" class="mb-4 text-ink">{i18n.t('Privacy policy')}</Text>
    <p class="text-body text-muted">
      {i18n.t('Last updated:')}
      <time datetime="2026-12-08">{formatLongDate('2026-12-08', i18n.locale)}</time>
    </p>
  </header>

  <nav aria-label={i18n.t('On this page')} class="mb-12 border-y border-stroke py-4">
    <ul class="flex flex-wrap gap-x-6 gap-y-3 text-body">
      <li><a href="#data" class={linkClass}>{i18n.t('Personal data')}</a></li>
      <li><a href="#legal-basis" class={linkClass}>{i18n.t('Legal basis')}</a></li>
      <li><a href="#your-rights" class={linkClass}>{i18n.t('GDPR rights')}</a></li>
      <li><a href="#retention" class={linkClass}>{i18n.t('Data retention')}</a></li>
    </ul>
  </nav>

  <Stack gap={12} class="leading-relaxed text-secondary">
    <section aria-labelledby="controller">
      <Text as="h2" variant="heading" class="mb-4 text-ink" id="controller">
        {i18n.t('Data controller')}
      </Text>
      <p>
        <Message
          message={'Adrien Pelfresne is the data controller for OpenStreetlifting. Contact: {email}.'}
          values={{ email }}
        />
      </p>
    </section>

    <section aria-labelledby="data">
      <Text as="h2" variant="heading" class="mb-4 text-ink" id="data">
        {i18n.t('Personal data')}
      </Text>
      <p class="mb-4">
        {i18n.t(
          'Athlete records come from results published by federations, organisers, competition platforms, and public posts, or supplied by contributors. Competition pages link to sources where available. Records can include:'
        )}
      </p>
      <ul class="mb-4 list-disc space-y-2 pl-4">
        <li>{i18n.t('Your name, including its original script, sex category, and country.')}</li>
        <li>{i18n.t('Competitions entered, dates, locations, divisions, and weight classes.')}</li>
        <li>
          {i18n.t(
            'Age, bodyweight, attempts, best lifts, totals, placings, scores, and participation status.'
          )}
        </li>
        <li>{i18n.t('A public Instagram handle, when an account has been matched to you.')}</li>
      </ul>
      <p class="mb-4">
        {i18n.t(
          'The site also calculates rankings and performance comparisons. Some missing bodyweights are estimated from published scores and marked as recovered in the data.'
        )}
      </p>
      <p class="mb-4">
        {i18n.t(
          'Emails contain your address and the information you send. GitHub contributions display your public account and contribution history.'
        )}
      </p>
      <p>
        {i18n.t(
          'After a name removal, a public removal record holds a keyed fingerprint of the name, matching details, and the replacement number to help prevent republication.'
        )}
      </p>
    </section>

    <section aria-labelledby="legal-basis">
      <Text as="h2" variant="heading" class="mb-4 text-ink" id="legal-basis">
        {i18n.t('Legal basis')}
      </Text>
      <p class="mb-4">
        {i18n.t(
          'I rely on legitimate interests under Article 6(1)(f) of the GDPR to preserve competition results, connect an athlete’s performances across events, and make the sport’s record accessible. Instagram links help readers find an athlete’s public account.'
        )}
      </p>
      <p class="mb-4">
        {i18n.t(
          'The same basis applies to answering enquiries and managing contributions. Handling privacy requests and maintaining the removal record relies on legal obligations under Article 6(1)(c).'
        )}
      </p>
    </section>

    <section aria-labelledby="sharing">
      <Text as="h2" variant="heading" class="mb-4 text-ink" id="sharing">
        {i18n.t('Data sharing')}
      </Text>
      <p class="mb-4">
        {i18n.t(
          'Athlete data is public through the website, API, and GitHub repository. Search engines can index it, and people worldwide can copy it.'
        )}
      </p>
      <p>
        {i18n.t(
          'OVH hosts the service and database on a VPS in France. PostHog hosts website analytics in the European Union. GitHub hosts the public repository. Public copies may be held outside the European Economic Area.'
        )}
      </p>
    </section>

    <section aria-labelledby="visitors">
      <Text as="h2" variant="heading" class="mb-4 text-ink" id="visitors">
        {i18n.t('Website analytics')}
      </Text>
      <p class="mb-4">
        {i18n.t(
          'You can browse without an account. Servers receive connection information, including your IP address and browser details, to deliver pages and protect the service, on the basis of legitimate interests under Article 6(1)(f).'
        )}
      </p>
      <p>
        {i18n.t(
          'PostHog, hosted in the European Union, measures visits and errors to help me understand how the site is used and fix problems, on the basis of legitimate interests under Article 6(1)(f). It can record pages, clicks, referral sources, browser and device details, and approximate location. It sets no cookies and keeps no identifier between visits.'
        )}
      </p>
    </section>

    <section aria-labelledby="your-rights">
      <Text as="h2" variant="heading" class="mb-4 text-ink" id="your-rights">
        {i18n.t('GDPR rights')}
      </Text>
      <p class="mb-4">
        {#snippet gdpr()}<a
            href="https://eur-lex.europa.eu/eli/reg/2016/679/oj/{{
              en: 'eng',
              fr: 'fra',
              de: 'deu',
              it: 'ita',
              pl: 'pol',
            }[i18n.locale]}"
            class={linkClass}
          >
            {i18n.t('GDPR')}
          </a>{/snippet}
        <Message
          message={'Subject to the conditions of the {gdpr}, you have the following rights:'}
          values={{ gdpr }}
        />
      </p>
      <ul class="list-disc space-y-3 pl-4">
        <li>
          {i18n.t(
            'Information about processing and access to your personal data (Articles 12–15).'
          )}
        </li>
        <li>{i18n.t('Rectification of inaccurate or incomplete data (Article 16).')}</li>
        <li>{i18n.t('Erasure of your personal data (Article 17).')}</li>
        <li>{i18n.t('Restriction of processing (Article 18).')}</li>
        <li>
          {i18n.t(
            'Portability of data you provided, where processing is automated and based on consent or contract (Article 20).'
          )}
        </li>
        <li>
          {i18n.t(
            'Objection to processing based on legitimate interests, on grounds relating to your particular situation (Article 21).'
          )}
        </li>
      </ul>
      <p class="mt-4">
        {i18n.t(
          'Athlete-result publication relies on legitimate interests. You can object to that processing.'
        )}
      </p>
      <p class="mt-4">
        <Message
          message={'To exercise these rights, email {email} with your athlete-page link or competition details.'}
          values={{ email }}
        />
      </p>
    </section>

    <section aria-labelledby="retention">
      <Text as="h2" variant="heading" class="mb-4 text-ink" id="retention">
        {i18n.t('Data retention')}
      </Text>
      <p class="mb-4">
        {i18n.t(
          'Competition results have no scheduled expiry: they form the sporting archive. Continued retention remains subject to your GDPR rights.'
        )}
      </p>
      <p>
        {i18n.t(
          'Removal records are kept while needed to prevent your name from being republished through future imports.'
        )}
      </p>
    </section>

    <section aria-labelledby="complaints">
      <Text as="h2" variant="heading" class="mb-4 text-ink" id="complaints">
        {i18n.t('Complaints')}
      </Text>
      <p>
        {#snippet cnil()}<a href="https://www.cnil.fr/fr/plaintes" class={linkClass}>
            {i18n.t('CNIL')}
          </a>{/snippet}
        <Message
          message={'You may lodge a complaint with the {cnil} or another competent supervisory authority (Article 77).'}
          values={{ cnil }}
        />
      </p>
    </section>
  </Stack>
</div>
