<script setup lang="ts">
// The developer's gallery, `#/dev/gallery` (ADR-0037): every token, found by reading the
// stylesheet, so a new one shows here unlisted; the accents, the type, and every icon. The
// look's chooser comes from the app, as one feature doesn't import another.
import type { Component } from 'vue'
import { useI18n } from 'vue-i18n'
import { isColour, readRules, rootTokens } from '../../ui/css'
import Icon from '../../ui/Icon.vue'
import { ICON_NAMES } from '../../ui/icons'
import { ACCENTS } from '../../ui/theme'
import tokensCss from '../../ui/tokens.css?raw'

defineProps<{ chooser?: Component }>()

const { t } = useI18n()
const tokens = rootTokens(readRules(tokensCss))
const colours = [...tokens.keys()].filter((name) => isColour(name, tokens))
const fontSizes = [...tokens.keys()].filter((name) => name.startsWith('--font-size'))
const others = [...tokens].filter(([name]) => !isColour(name, tokens) && !fontSizes.includes(name))
const swatch = (name: string) => ({ background: `var(${name})` })
</script>

<template>
  <main class="gallery">
    <h1>{{ t('gallery.title') }}</h1>
    <p class="intro">{{ t('gallery.intro') }}</p>
    <p>
      <a href="#/dev/gallery/controls">{{ t('gallery.controls') }}</a>
      ·
      <a href="#/dev/gallery/choosers">{{ t('gallery.choosers') }}</a>
      ·
      <a href="#/dev/gallery/overlays">{{ t('gallery.overlays') }}</a>
      ·
      <a href="#/dev/gallery/schemas">{{ t('gallery.schemas') }}</a>
    </p>

    <section v-if="chooser">
      <h2>{{ t('gallery.look') }}</h2>
      <component :is="chooser" />
    </section>

    <section>
      <h2>{{ t('gallery.colours') }}</h2>
      <ul class="swatches">
        <li v-for="name in colours" :key="name" class="swatch">
          <span class="chip" :style="swatch(name)" />
          <code>{{ name }}</code>
        </li>
      </ul>
    </section>

    <section>
      <h2>{{ t('gallery.accents') }}</h2>
      <ul class="accents">
        <li v-for="accent in ACCENTS" :key="accent" class="accent" :data-accent="accent">
          <span class="fill">{{ t(`look.accents.${accent}`) }}</span>
          <span class="fill hover">{{ t('gallery.hover') }}</span>
          <span class="fill active">{{ t('gallery.held') }}</span>
          <span class="as-text">{{ t('gallery.asText') }}</span>
          <span class="tint">{{ t('gallery.tint') }}</span>
        </li>
      </ul>
    </section>

    <section>
      <h2>{{ t('gallery.type') }}</h2>
      <p v-for="name in fontSizes" :key="name" class="type" :style="{ fontSize: `var(${name})` }">
        <code>{{ name }}</code> {{ t('gallery.sample') }}
      </p>
    </section>

    <section>
      <h2>{{ t('gallery.sizes') }}</h2>
      <dl class="sizes">
        <template v-for="[name, value] in others" :key="name">
          <dt>
            <code>{{ name }}</code>
          </dt>
          <dd>{{ value }}</dd>
        </template>
      </dl>
    </section>

    <section>
      <h2>{{ t('gallery.icons') }}</h2>
      <ul class="icons">
        <li v-for="name in ICON_NAMES" :key="name">
          <Icon :name="name" large />
          <code>{{ name }}</code>
        </li>
      </ul>
    </section>
  </main>
</template>

<style scoped>
.gallery {
  display: grid;
  gap: var(--space-6);
  max-width: 72rem;
  margin: 0 auto;
  padding: var(--space-6);
}

section {
  display: grid;
  gap: var(--space-3);
}

ul {
  margin: 0;
  padding: 0;
  list-style: none;
}

.intro,
dt {
  color: var(--text-muted);
}

.swatches {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(16rem, 1fr));
  gap: var(--space-2);
}

.swatch,
.icons li {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

.chip {
  width: var(--control);
  height: var(--control-compact);
  border: var(--hairline) solid var(--line-hairline);
  border-radius: var(--radius-control);
}

.accents {
  display: grid;
  gap: var(--space-2);
}

.accent {
  display: grid;
  grid-template-columns: 2fr repeat(4, 1fr);
  gap: var(--space-2);
}

.accent > span {
  display: flex;
  align-items: center;
  min-height: var(--control);
  padding: 0 var(--space-3);
  border-radius: var(--radius-control);
}

.fill {
  background: var(--accent-fill);
  color: var(--accent-on-fill);
  font-weight: var(--weight-semibold);
}

.fill.hover {
  background: var(--accent-fill-hover);
}

.fill.active {
  background: var(--accent-fill-active);
}

.as-text {
  border: var(--hairline) solid var(--accent-text);
  color: var(--accent-text);
}

.tint {
  background: var(--accent-tint);
}

.sizes {
  display: grid;
  grid-template-columns: max-content 1fr;
  gap: var(--space-1) var(--space-4);
}

.icons {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-4);
}
</style>
