# Form capabilities

What a form and property-editor library covers, from established toolkits, and where `egui_mineral::form`
stands. New form work and adopter feedback start from a row here: a request is a row covered (point to its
recipe), missing (add the row, then the API) or out of scope (say why). Recipes and the tests that pin them are
in the [forms cookbook](forms-cookbook.md).

References:
[React Hook Form](https://react-hook-form.com/api/usefieldarray/) (field arrays, dirty fields, `setFocus`),
[immer patches](https://immerjs-immer-preview-prod.vercel.app/nl/patches) (edits with a path and an inverse),
[Blender RNA](https://docs.blender.org/api/5.1/bpy.types.bpy_prop.html) (`path_from_id`, update callbacks),
[QtPropertyBrowser](https://github.com/commontk/QtPropertyBrowser) (managers per type, modified state),
[WPF `Button.IsDefault`](https://learn.microsoft.com/ko-kr/dotnet/api/system.windows.controls.button.isdefault)
(Enter and Esc in dialogs, bindings committing on focus loss),
[TanStack Table rows](https://tanstack.com/table/latest/docs/guide/rows.md) (display index vs `row.index`,
`getRowId`),
[WCAG ARIA14](https://www.w3.org/WAI/WCAG21/Techniques/aria/ARIA14) and
[APG names and descriptions](https://www.w3.org/WAI/ARIA/apg/practices/names-and-descriptions) (names without a
visible label),
[i18n-embed-fl](https://docs.rs/crate/i18n-embed-fl/0.9.1) (compile-time message checks, fallback locale only).

| Area | Capability | Reference | Status |
|---|---|---|---|
| Binding | Typed fields of the app's struct, no string keys | RHF `register`, Blender RNA | covered: `#[derive(Form)]`, `T::KEYS` |
| Binding | Commit per keystroke, or on Enter and focus loss | WPF `UpdateSourceTrigger` | covered: `Interaction::{typing, commit, blur}` |
| Binding | Uncommitted drafts reach the app when the field is not drawn again | WPF focus-loss binding bug | covered: `FormResponse::pending`, `edit::commit_pending` |
| Binding | Optional values and optional nested values | RHF `shouldUnregister` | covered: `Option<T>`, `#[form(nested)]` on `Option<U>` |
| Binding | Runtime schemas | Qt variant managers | covered: `DynSchema`, `DynForm` |
| Lists | Insert, remove, reorder, drag with a drop line | RHF `useFieldArray` | covered: `ListControls`, `ListItem` |
| Lists | Item identity across re-sorts of the stored list | TanStack `getRowId` | covered: keyed lists |
| Lists | Display order other than stored order, edits at storage indices, focus stays with a moved item | TanStack display index vs `row.index` | covered: `ListKey::sorted_by`, `#[form(list, sort_by = ..)]` |
| Lists | Live displacement while dragging | Next, Sortable.js | out of scope: drop line plus one `Moved` edit |
| History | Typed edits with their inverse | immer `inversePatches` | covered: `FormModel::apply` |
| History | Field an edit sets, for undo labels, logs, dirty marks | immer patch `path`, Blender `path_from_id` | covered: `FormModel::edit_path`, `FieldId` |
| History | Per-field dirty and touched, reset | RHF `dirtyFields`, Qt `isModified` | covered: `FormState` |
| Rules | Rules declared once, run without a UI | RHF resolvers shared with the server | covered: `T::report`, `key.spec(&value, &ctx)`, `FormModel::conform` |
| Rules | Conforming keeps stored digits beyond those shown; NaN leaves a range | Blender RNA `ui_range` precision vs hard range | covered: `FormModel::conform`, `NumberRange` |
| Rules | Cross-field and server errors | RHF `setError` | covered: `check = path`, `finish_submit` |
| Rules | Focus the first invalid field | RHF `shouldFocusError`, `setFocus` | covered: `FormResponse::{first_invalid, field_id}` |
| Labels | Label column, sections, tables | Qt property browser | covered: `LabelGrid`, kit `FormGrid`, `Table` |
| Labels | Row spanning both label grid columns, e.g. a full-width check box | Qt `QFormLayout::addRow(widget)` | covered: `Cell::span(2)` in `LabelGrid` |
| Labels | A disabled field's label looks disabled | WinUI `TextControlHeaderForegroundDisabled` | covered: `FormRow::Field::disabled`, `LabelGrid` |
| Labels | Accessible name without a drawn label | ARIA14 `aria-label` | covered: `FormUi::hidden_label` |
| Labels | Visible label is the accessible name | WCAG 2.5.3 | covered: `labelled_by` |
| Dialogs | Enter presses the default action, after committing the draft | WPF `IsDefault` | covered: `Form::submit_on_enter` |
| Dialogs | Esc cancels | WPF `IsCancel` | covered: core `ModalFocus` |
| i18n | Message ids and arguments checked at compile time | i18n-embed-fl | covered: `messages!` |
| i18n | Every locale complete, checked at compile time | none of the references | covered: `messages!(.., locales = ..)` |
| Layout | Least height per row, e.g. a read-out among editors | WPF `RowDefinition.MinHeight` | covered: `Cell::min_height` |
| Layout | Absent optional values as greyed rows | Next | out of scope: hidden by default |
