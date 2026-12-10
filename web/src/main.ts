// Starts the app in the page, with its tokens and base styles (ADR-0037).
import './ui/tokens.css'
import './ui/base.css'
import { createTeteraApp } from './app/create'

createTeteraApp().mount('#app')
