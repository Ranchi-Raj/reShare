# DESIGN.md — reShare

## 1. Brand & Visual Identity

- **Theme:** Arctic Glass — Light Mode.
- **Tone:** Fast, premium, refreshing, minimal and sophisticated.
- **Design style:** Airy Minimalism + Liquid Glass Morphism + Bento Grid + Native Desktop Aesthetics.
- **Dominant colours:** Sky blue and white, complemented by ice blue, deep slate and subtle periwinkle.
- **Visual identity:** Frosted white surfaces, soft blue gradients, translucent glass panels, reflective borders and refined shadows.
- Maintain a spacious, lightweight and cohesive visual experience.
- Avoid generic SaaS aesthetics, excessive decoration and visual clutter.
- Prioritise visual clarity and information hierarchy.

## 2. Colour Palette

Use centralised semantic design tokens. Do not hardcode colours inside individual components.

| Token | Colour | Hex |
|---|---|---|
| App canvas | Ice White | `#F4F9FF` |
| Secondary background | Powder Blue | `#EAF4FF` |
| Primary surface | Pure White | `#FFFFFF` |
| Secondary surface | Frosted Blue | `#F0F7FF` |
| Brand primary | Sky Blue | `#38BDF8` |
| Primary action | Ocean Blue | `#0369A1` |
| Action hover | Deep Ocean | `#075985` |
| Active / selected surface | Light Sky | `#E0F2FE` |
| Ambient glow | Glacier Blue | `#BAE6FD` |
| Secondary accent | Soft Periwinkle | `#C7D2FE` |
| Glass reflection | Pure White | `#FFFFFF` |
| Primary text | Deep Slate | `#172B40` |
| Secondary text | Slate Blue | `#475569` |
| Meta text | Cool Slate | `#64748B` |
| Border / divider | Frost Grey | `#DCE6EF` |
| Focus ring | Bright Sky | `#0284C7` |
| Success | Emerald Teal | `#0F766E` |
| Success background | Mint Mist | `#E6F8F3` |
| Warning | Warm Amber | `#A16207` |
| Warning background | Pale Amber | `#FFF7E0` |
| Error | Soft Crimson | `#DC2626` |
| Error background | Rose Mist | `#FFF1F2` |

### Colour Rules

- White and ice white must remain visually dominant.
- Use sky blue for branding, highlights, progress indicators and decorative accents.
- Use ocean blue for primary CTAs with white typography.
- Use deep slate instead of pure black.
- Use pale sky blue for selected components and active navigation.
- Use periwinkle sparingly in ambient gradients.
- Reserve teal, amber and crimson for semantic states.
- Maintain WCAG AA contrast, including over translucent surfaces.

### Colour Distribution

- 65% — White and Ice White.
- 20% — Powder Blue and Frosted Blue.
- 10% — Sky Blue and Ocean Blue.
- 5% — Secondary accents and semantic colours.

## 3. Typography

### Font Families

- **Plus Jakarta Sans:** Branding, headings and page titles.
- **DM Sans:** Body text, navigation, buttons, labels and file names.
- **JetBrains Mono:** Technical values, percentages, speeds and numerical information.

| Component | Size | Weight |
|---|---|---|
| App branding | 24px | 800 |
| Hero heading | 28–32px | 700 |
| Screen title | 20–24px | 700 |
| Section heading | 16–18px | 600 |
| Body text | 14px | 400–500 |
| Buttons / navigation | 14px | 500–600 |
| Meta information | 12–13px | 400–500 |
| Technical values | 12–14px | 400–500 |
| Highlighted metrics | 24–28px | 600–700 |

### Typography Rules

- Heading letter spacing: -0.02em.
- Body line height: 1.5–1.6.
- Heading line height: 1.2–1.3.
- Use tabular numerals for numerical values.
- Maintain clear visual hierarchy.
- Avoid excessive uppercase text.
- Avoid oversized headings and unnecessary bold text.
- Truncate long file names while preserving extensions.
- Use consistent system font fallbacks.

## 4. Layout & Spacing

- **Base spacing unit:** 4px.
- **Spacing scale:** 4px, 8px, 12px, 16px, 24px, 32px and 48px.
- **Desktop screen padding:** 24px.
- **Mobile screen padding:** 16px.
- **Card padding:** 16–24px.
- **Grid gap:** 12–16px.
- Use responsive Bento Grid layouts where appropriate.
- Maintain balanced whitespace and compact information density.
- Use consistent alignment across all sections.
- Prefer subtle surface separation over heavy dividers.
- Avoid unnecessary nested cards, oversized containers and excessive whitespace.
- Maintain consistent visual hierarchy across desktop and mobile layouts.
- Use an Instagram outline icon and `@raj_adi3` in the **Contact developer** card. Make the entire card link to `https://www.instagram.com/raj_adi3`. On the pairing website, place it at the bottom right and let it follow the content on longer pages.

### Desktop App Workspace

- Use `reShare - Send files across desktops mobiles tabs` as the Windows window title.
- Above 840px, use a two-column setup row. Place the reShare logo symbol and visible **reShare** title above the **Save location** card on the left. Place the glass **Connect a device** panel on the right.
- Put the **Contact developer** card directly below **Save location** at the same width.
- In the pairing panel, place the QR code above **Refresh link** on the left. Place the join-link field and **Copy link** side by side on the right, with the expiration time and network adapter underneath.
- Show **Devices** and **Transfers** in a single full-width card beneath the setup row. Give both columns equal space and separate them with a frost-grey vertical divider.
- Give each list a 224px-high scroll area with a stable scrollbar gutter. Keep the headings above the scroll areas and let each list scroll independently by mouse, touch, or keyboard.
- At widths of 840px or less, stack the logo, save location, contact card, pairing panel, and activity card in that order. Stack **Devices** above **Transfers** with a horizontal divider. At 440px or less, stack the QR code and refresh control above the pairing link and adapter.

### Border Radius

| Component | Radius |
|---|---|
| Small controls | 6–8px |
| Buttons | 10–12px |
| Inputs | 10–12px |
| Standard cards | 16px |
| Hero panels | 20–24px |
| Dialogs | 20–24px |
| Floating navigation | 20–24px |
| Badges and chips | Pill-shaped |

## 5. Liquid Glass Morphism

### Glass Surfaces

- Use translucent white surfaces with 70–90% opacity.
- Apply 16–24px backdrop blur.
- Apply 120–140% backdrop saturation.
- Use subtle white reflective borders.
- Add cool blue-grey outlines where additional separation is required.
- Use restrained inner highlights and layered shadows.
- Maintain sharp, readable typography over glass surfaces.
- Concentrate glass effects on navigation, hero panels, dialogs, menus and popovers.
- Use opaque white surfaces for dense information regions.
- Avoid excessive transparency and visual distortion.

### Ambient Gradients

- Use an ice-white base canvas.
- Introduce soft sky-blue radial gradients near screen corners.
- Use glacier blue and soft periwinkle as secondary mesh-gradient colours.
- Maintain decorative gradient opacity around 8–15%.
- Keep ambient gradients organic, subtle and diffused.
- Avoid harsh transitions and highly saturated gradients.

### Shadows & Elevation

| Elevation | Shadow |
|---|---|
| Small controls | `0 2px 8px rgba(30,64,100,0.05)` |
| Standard cards | `0 4px 16px rgba(30,64,100,0.06)` |
| Floating panels | `0 8px 32px rgba(30,64,100,0.10)` |
| Primary CTA | `0 4px 12px rgba(3,105,161,0.18)` |

- Use soft, diffused, blue-tinted shadows.
- Avoid harsh black shadows.
- Use elevation consistently to communicate visual hierarchy.
- Combine subtle borders and shadows instead of relying exclusively on either.

## 6. Iconography

- **Primary icon library:** Lucide Icons.
- Maintain consistent 1.5–1.75px stroke widths.
- Prefer rounded, minimal outline icons.
- Use deep slate for neutral icons.
- Use ocean blue for active and primary-action icons.
- Use pale blue icon containers where appropriate.
- Avoid mixing incompatible icon styles.

| Icon category | Size |
|---|---|
| Inline icons | 14–16px |
| Standard icons | 18–20px |
| Navigation icons | 20–22px |
| Feature icons | 24–32px |
| Empty-state illustrations | 40–48px |

## 7. Component Styling

### Primary Buttons

- Solid ocean-blue background with white typography.
- Optional gradient: `#0284C7 → #0369A1`.
- Height: 44–48px.
- Prominent CTAs: 48–56px.
- Border radius: 10–12px.
- Subtle blue shadow and restrained top-edge reflection.
- Darker ocean-blue hover state.

### Secondary Buttons

- White or frosted-blue background.
- Thin frost-grey border.
- Ocean-blue or deep-slate typography.
- Pale sky-blue hover surface.
- Minimal elevation.

### Compact Desktop Actions

- Use compact buttons for **Change folder** and **Open folder** in the save location card, **Send files** and **Disconnect** in the device list, and **Copy link** and **Refresh link** in the pairing panel.
- Use a 32px minimum height and 4px vertical padding with a fine pointer. Keep a 48px minimum height for touch. Use 8px horizontal padding and an 8px corner radius.
- Match the join-link field to the same heights and vertical padding for each pointer type. Use the standard input radius and horizontal padding.

### Device Row Actions

- Show **Send files** and **Disconnect** beneath the selected device only while it is connected. Selecting another device moves the actions to that device.
- Keep **Send files** as the primary action and use the danger treatment for **Disconnect**.

### Cards & Panels

- White or translucent-white surfaces.
- Standard radius: 16px.
- Prominent panels: 20–24px.
- Subtle blue-grey borders.
- Restrained shadows.
- Consistent internal spacing.
- Avoid heavy outlines and excessive elevation.

### Navigation

- Floating white or frosted-glass surfaces.
- Active items use pale sky-blue backgrounds.
- Active icons and labels use ocean blue.
- Inactive items use muted slate.
- Rounded selection indicators.
- Minimal separators.
- Maintain consistent visual weight across navigation items.

### Inputs & Dropdowns

- White or lightly tinted backgrounds.
- Thin frost-grey borders.
- Rounded corners of 10–12px.
- Muted slate placeholder text.
- Sky-blue focus rings.
- Subtle hover and active states.
- Avoid heavy outlines.

### Tabs & Filter Chips

- Compact rounded or pill-shaped controls.
- Active items use pale sky-blue backgrounds and ocean-blue typography.
- Inactive items remain visually neutral.
- Use subtle transitions between selected states.

### File Drop Zones

- Frosted-blue background.
- Thin dashed sky-blue border.
- Rounded corners of 16–20px.
- Minimal outline iconography.
- Slightly stronger blue tint for highlighted states.

### Progress Indicators

- Sky-blue progress fill.
- Pale-blue progress track.
- Rounded ends.
- Progress bar height: 4–6px.
- Use ocean-blue text for highlighted percentages.
- Use emerald teal for completed states.
- Maintain consistent visual dimensions.

### Status Badges

- Compact pill-shaped appearance.
- Soft tinted backgrounds.
- Medium-weight typography.
- Minimal icons or status dots.
- Success: Mint Mist + Emerald Teal.
- Warning: Pale Amber + Warm Amber.
- Error: Rose Mist + Soft Crimson.
- Neutral: Frosted Blue + Cool Slate.

### Dialogs & Popovers

- Frosted-white or opaque-white surfaces.
- Corner radius: 20–24px.
- Reflective edges and soft floating shadows.
- Muted blue-grey backdrop overlays.
- Clear visual hierarchy between primary and secondary elements.

### Tooltips & Toasts

- Compact rounded surfaces.
- Subtle shadows and thin borders.
- Consistent typography and iconography.
- Semantic accents without excessive colour saturation.

### Scrollbars

- Thin and unobtrusive.
- Transparent or ice-white track.
- Muted blue-grey thumb.
- Rounded ends.
- Slightly stronger colour on hover.

### Empty States

- Minimal outline illustrations.
- Soft blue icon containers.
- Muted slate supporting typography.
- Generous but balanced whitespace.
- Avoid large decorative illustrations.

### QR Codes

- Pure white, opaque background.
- High-contrast dark foreground.
- Clear quiet zone.
- No gradients, transparency or reflective effects over the code.

## 8. Motion & Micro-interactions

| Component | Duration |
|---|---|
| Buttons | 150–200ms |
| Inputs and tabs | 150–200ms |
| Cards | 200–250ms |
| Navigation | 200–250ms |
| Dialogs | 200–300ms |
| Tooltips | 150–200ms |

- Prefer ease-out and restrained spring transitions.
- Use opacity and transform-based animations.
- Limit hover scaling to 1.01–1.02.
- Use subtle elevation changes on hover.
- Maintain smooth colour and background transitions.
- Use restrained fade-and-slide effects for floating elements.
- Avoid bouncing, excessive scaling and elaborate entrance animations.
- Avoid continuous animated backgrounds.
- Respect prefers-reduced-motion.

## 9. Visual States & Accessibility

- Maintain consistent hover, focus, pressed, selected, disabled and loading appearances.
- Use a visible 2px sky-blue keyboard focus ring.
- Maintain WCAG AA colour contrast.
- Pair semantic colours with icons or text.
- Use clear visual separation between interactive and non-interactive elements.
- Maintain consistent touch-target sizing.
- Avoid communicating information exclusively through colour.
- Ensure translucent surfaces remain readable under varying backgrounds.
- Maintain consistent styling across all supported screen sizes.

## 10. Design Consistency

- Treat this file as the authoritative visual design specification.
- Centralise all colours, typography, spacing, radii, shadows and motion tokens.
- Maintain a single cohesive Arctic Glass visual language throughout the application.
- Reuse consistent component styling across screens.
- Prefer understated sophistication over decorative complexity.
- Keep white and sky blue dominant.
- Use gradients, glass effects and shadows selectively.
- Avoid neon colours, harsh borders, heavy shadows and excessive saturation.
- Avoid unnecessary 3D effects, excessive glass transparency and generic dashboard aesthetics.
- Every visual element should reinforce clarity, simplicity and the premium native desktop appearance.
