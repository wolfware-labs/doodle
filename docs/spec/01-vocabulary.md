# Doodle Specification 1: Vocabulary

This is the planned vocabulary. No control exists yet, and each linked issue adds its part.

A gauge displays a `Value`. A slider edits one. Both take `Minimum` and `Maximum` for the ends of the scale.

Doodle builds its own controls on Artic primitives, [even where Artic plans a similar control](#controls-artic-also-has). A new control must meet the [control checklist](#control-checklist).

## Package and XAML namespace

Install `doodle-ui` and use `doodle` in Rust. In XAML use `xmlns:d="https://doodleui.dev/ui"`. This address names several defining crates. Nothing downloads from it. `using:doodle` looks for the exact defining path, so it misses re-exports. With the address, the same `d:` prefix works for types from different crates.

List `artic` and `doodle-ui` in both `[dependencies]` and `[build-dependencies]`. The app uses the types at run time. The build script needs their registrations to compile the views. Enable `xaml-compiler` on both build dependencies only.

In [the app's build script](../../README.md#compile-xaml-views), start with Artic's maps. Call `doodle::xaml::add_namespaces` to associate the address with the crates that define Doodle types. Call `doodle::xaml::add_paths` so the generated Rust code can reach those crates through `doodle`, for example at `::doodle::controls`. Pass the paths to `artic::view::compile_dir` when compiling the views.

## Shared vocabulary

A type uses every member of each set in its **Shared** column under [Control types](#control-types). Add those names to the type's own [properties](#properties) and [events](#events) to find all its Doodle members.

A one-way binding reads from the app. A two-way binding also writes changes back to the app. A property marked two-way supports this, and the view still writes `Mode=TwoWay`. When the direction depends on the control's category, the cell gives both. A read-only property reports a result that only the control can set. Events have no binding direction.

| Set | Name | Kind | Binding | Meaning |
|---|---|---|---|---|
| `Density` | `Density` | property | one-way | Inherited sizes for padding, row height and targets. |
| `Field` | `Error` | property | one-way | Problem the app reports for this field. |
| `Field` | `Help` | property | one-way | Hint below the field. |
| `Field` | `IsReadOnly` | property | one-way | Allow selection and copying while preventing edits. |
| `Field` | `Label` | property | one-way | Name shown above the field. |
| `Field` | `Prefix` | property | one-way | Fixed text before the entry. |
| `Field` | `Suffix` | property | one-way | Fixed text after the entry. |
| `ItemTemplate` | `ItemTemplate` | property | one-way | How to display one item, or its page in `Tabs`. |
| `Items` | `Items` | property | one-way | The list the control exists to show. |
| `Look` | `Look` | property | one-way | Inherited choices for form, including typeface, line weight and corners. |
| `Scale` | `Maximum` | property | one-way | Upper limit or end of a scale. |
| `Scale` | `Minimum` | property | one-way | Lower limit or start of a scale. |
| `Selected` | `Selected` | property | two-way | The current pick, the most recent of several, or the whole range in `Range`. |
| `Selected` | `SelectedChanged` | event | - | The selection changed. |
| `Value` | `Value` | property | one-way; two-way in `Inputs` | The value shown or edited. |
| `Value` | `ValueChanged` | event | - | The value changed. |

Every Doodle control has `Density`. It defaults to `Comfortable`. Pick `Compact` to fit more on screen or `Touch` for larger targets. Set `Density` on one control or `d:Theming.Density` on a parent. The two forms use the same key. Setting `Density` does not change Artic's controls.

Use `Items` for the main list. Name other lists for what they contain, such as `Attachments`, `Swatches`, `BlockedDays` or `Marks`. A control can take `Items` without taking an `ItemTemplate`.

When several items can be picked, `SelectionMode` controls how many. `ListView`, `DataGrid` and `TreeView` default to `Single` and also support `Multiple`. In `Multiple`, `SelectedItems` holds every pick and `Selected` holds the most recent one. The grid's `SelectionUnit` chooses rows or cells.

`DatePicker` and `Calendar` support `Single` and `Range`. Set `SelectionMode="Range"` on `DatePicker` to pick the two ends. `Calendar` also supports `Multiple`, the only mode in which it uses `SelectedItems`. In `Range`, `Selected` holds the whole range and changes at the second pick. [#68](https://github.com/wolfware-labs/doodle/issues/68) decides the type of `Selected` and the default mode. Both use `Minimum` and `Maximum` for date limits. `TimePicker` uses `Value` for the time.

### Palette, density and look

Each setting follows the nearest ancestor that supplies it, unless the element sets its own value. A palette sets the colors. Density sets padding and row height. The look chooses the typeface, line weight, corners and other details of form.

In application styles, set `DoodleTheme.Palette` to `Daylight` (the default), `Midnight`, `ControlRoom` or `Soft`. Only `DoodleTheme` exposes the `Look` property ([#45](https://github.com/wolfware-labs/doodle/issues/45)). Choose `Modern` (the default), `Instrument`, `Friendly`, `Technical` or `Classic`. In Rust the app can also define its own look.

A control reads palette and look choices through one shared reader ([#103](https://github.com/wolfware-labs/doodle/issues/103)). It never checks a preset name. The reader adds no public properties. `Modern` inherits the app font. Other looks use a fallback family if their preferred font is missing. A Doodle container leaves the fonts of Artic children alone. The optional fonts in [#104](https://github.com/wolfware-labs/doodle/issues/104) require no new property.

In every look, keep the gauge bands and lamp shapes, join measured samples with straight lines and preserve the case of units. For example, changing `mW` to `MW` changes the reading. Pair each state color with a shape, pattern, width or words.

## Control types

The **Issue** column identifies the first issue for each type. A row can precede its implementation. **Kind** describes the type's role in Doodle.

- Only a control needs a `ControlInfo` entry with its category, summary, sample and keys.
- A part belongs to a control. For example, each `GaugeBand` describes one range on a gauge.
- A configuration object supplies settings. The `Width` of a `GridColumn` is an Artic grid length.
- A value carries data. A `Toast` is a message shown by `ToastHost`. Its text and action are set in Rust and have no rows in the property table.

| Category | Type | Kind | Shared | Issue |
|---|---|---|---|---|
| Charts | `AreaChart` | control | `Density`, `Scale` | #33 |
| Charts | `BarChart` | control | `Density`, `Scale` | #34 |
| Layout and navigation | `Breadcrumb` | control | `Density`, `Items` | #85 |
| Scheduling | `Calendar` | control | `Density`, `Scale`, `Selected` | #68 |
| AI | `ChatView` | control | `Density`, `ItemTemplate`, `Items` | #93 |
| Inputs | `ColorPicker` | control | `Density`, `Field`, `Value` | #71 |
| Charts | `ColumnChart` | control | `Density`, `Scale` | #34 |
| Inputs | `ComboBox` | control | `Density`, `Field`, `ItemTemplate`, `Items`, `Selected` | #67 |
| Layout and navigation | `ContextMenu` | control | `Density` | #84 |
| Data | `DataGrid` | control | `Density`, `Items`, `Selected` | #76 |
| Inputs | `DatePicker` | control | `Density`, `Field`, `Scale`, `Selected` | #69 |
| Feedback | `Dialog` | control | `Density` | #88 |
| Feedback | `DialogButton` | part | - | #88 |
| Charts | `DonutChart` | control | `Density` | #35 |
| Theming | `DoodleTheme` | config | `Look` | #45 |
| Inputs | `FileUpload` | control | `Density` | #72 |
| Automation | `GaugeBand` | part | - | #26 |
| Data | `GridColumn` | config | - | #76 |
| Charts | `LineChart` | control | `Density`, `Scale` | #33 |
| Automation | `LinearGauge` | control | `Density`, `Scale`, `Value` | #27 |
| Data | `ListView` | control | `Density`, `ItemTemplate`, `Items`, `Selected` | #75 |
| Inputs | `MaskedInput` | control | `Density`, `Field`, `Value` | #65 |
| Layout and navigation | `MenuBar` | control | `Density` | #84 |
| Layout and navigation | `MenuItem` | part | `Items` | #84 |
| Layout and navigation | `MenuSeparator` | part | - | #84 |
| Inputs | `NumericInput` | control | `Density`, `Field`, `Scale`, `Value` | #64 |
| Charts | `PieChart` | control | `Density` | #35 |
| Feedback | `Popover` | control | `Density` | #87 |
| Feedback | `ProgressBar` | control | `Density`, `Scale`, `Value` | #29 |
| AI | `PromptBox` | control | `Density`, `Field` | #94 |
| Automation | `RadialGauge` | control | `Density`, `Scale`, `Value` | #26 |
| Feedback | `Skeleton` | control | `Density` | #30 |
| Feedback | `SkeletonShape` | part | `Density` | #30 |
| Inputs | `Slider` | control | `Density`, `Scale`, `Value` | #66 |
| Charts | `Sparkline` | control | `Density`, `Scale` | #36 |
| Layout and navigation | `Splitter` | control | `Density` | #81 |
| Layout and navigation | `SplitterPane` | part | - | #81 |
| Automation | `StatusLamp` | control | `Density` | #28 |
| Layout and navigation | `Step` | part | - | #86 |
| Layout and navigation | `Stepper` | control | `Density`, `Items`, `Selected` | #86 |
| AI | `StreamingText` | control | `Density` | #92 |
| AI | `SuggestionChips` | control | `Density`, `Items` | #95 |
| Layout and navigation | `Tab` | part | - | #82 |
| Layout and navigation | `Tabs` | control | `Density`, `ItemTemplate`, `Items`, `Selected` | #82 |
| Theming | `ThemeKey` | config | - | #46 |
| Theming | `Theming` | config | `Density` | #25 |
| Inputs | `TimePicker` | control | `Density`, `Field`, `Scale`, `Value` | #70 |
| Feedback | `Toast` | value | - | #89 |
| Feedback | `ToastHost` | control | `Density`, `Items` | #89 |
| Layout and navigation | `TreeView` | control | `Density`, `ItemTemplate`, `Items`, `Selected` | #83 |
| Data | `VirtualList` | control | `Density`, `ItemTemplate`, `Items` | #59 |

Three pairs of chart types share their code.

- `LineChart` and `AreaChart` connect measured samples.
- On `BarChart` and `ColumnChart`, `XTitle` names the categories and `YTitle` names the values, even for horizontal bars.
- `PieChart` and `DonutChart` accept `None`, `Name`, `Percent` or `NameAndPercent` for `Labels`. Only `DonutChart` has `CenterText`.

A `Sparkline` uses `Kind` to select `Line`, `Area` or `Bars`. In Rust, supply the data for each chart and set series colors where supported. You can also replace a sparkline's summary or mark it as decorative. These Rust methods have no entries in the property table.

## Controls Artic also has

Artic plans some controls that overlap with Doodle's, such as `Slider`, `ComboBox` and `TabControl`. Doodle still builds its own, for three reasons:

- Doodle cannot extend an Artic control. [Artic has no control class hierarchy](https://github.com/wolfware-labs/artic/blob/65a8d305d939a0a989f3202c25be31656faa60f3/docs/spec/technical_spec.md#element-traits-and-composition), and a type name in a style selector matches only that exact type.
- A wrapper would show two sets of names, such as Artic's `SelectedItem` beside Doodle's `Selected`.
- Artic gives a control from another crate the same access as its own.

Doodle decides the names, look and behavior of these controls and builds them on parts from Artic. Two of these parts, `TextBox` and `ScrollViewer`, are whole controls that Doodle places inside its own. From a third, `ItemsControl`, it takes only the rule for how `Items` accepts a list. No Doodle control waits for the Artic control it overlaps with. For example, Doodle's `Slider` needs focus and pointer capture from Artic, but not Artic's `Slider`.

The table names the main Artic parts behind each control. It is not a full list: the parts that Doodle's controls share need more. Each link leads to the Artic issue that adds the part.

| Control | Main Artic parts |
|---|---|
| `Slider` | [focus](https://github.com/wolfware-labs/artic/issues/78), [pointer capture](https://github.com/wolfware-labs/artic/issues/77) |
| `ComboBox` | [popup](https://github.com/wolfware-labs/artic/issues/134), [`TextBox`](https://github.com/wolfware-labs/artic/issues/89), [observable list](https://github.com/wolfware-labs/artic/issues/123), [`ItemsControl` list rule](https://github.com/wolfware-labs/artic/issues/124) |
| `Tabs` | [content](https://github.com/wolfware-labs/artic/issues/86), [popup](https://github.com/wolfware-labs/artic/issues/134), [pointer capture](https://github.com/wolfware-labs/artic/issues/77) |
| `TreeView` | [`ScrollViewer`](https://github.com/wolfware-labs/artic/issues/92), [item templates](https://github.com/wolfware-labs/artic/issues/125) |
| `Splitter` | [pointer capture](https://github.com/wolfware-labs/artic/issues/77) |
| `MenuBar`, `ContextMenu` | [popup](https://github.com/wolfware-labs/artic/issues/134), [commands](https://github.com/wolfware-labs/artic/issues/97), [key gestures](https://github.com/wolfware-labs/artic/issues/99) |
| `Popover` | [popup](https://github.com/wolfware-labs/artic/issues/134), [content](https://github.com/wolfware-labs/artic/issues/86) |

Both libraries plan some types with the same name, such as `Slider`, `ComboBox` and `TreeView`. In a view, the `d:` prefix selects Doodle's. In Rust, import the type from `artic` or from `doodle`.

## Properties

List a property here when its owner uses it outside a shared set. For example, `StatusLamp` uses `Label` without the other `Field` properties. Universal Artic members such as `Margin` are implicit.

| Type | Property | Binding |
|---|---|---|
| `AreaChart` | `Stacked` | one-way |
| `AreaChart` | `XTitle` | one-way |
| `AreaChart` | `YTitle` | one-way |
| `BarChart` | `ShowValues` | one-way |
| `BarChart` | `Stacked` | one-way |
| `BarChart` | `XTitle` | one-way |
| `BarChart` | `YTitle` | one-way |
| `Breadcrumb` | `Command` | one-way |
| `Breadcrumb` | `TextField` | one-way |
| `Calendar` | `BlockedDays` | one-way |
| `Calendar` | `FirstDayOfWeek` | one-way |
| `Calendar` | `Marks` | one-way |
| `Calendar` | `Month` | two-way |
| `Calendar` | `SelectedItems` | two-way |
| `Calendar` | `SelectionMode` | one-way |
| `Calendar` | `ShowWeekNumbers` | one-way |
| `Calendar` | `Today` | one-way |
| `ChatView` | `ContentField` | one-way |
| `ChatView` | `RetryCommand` | one-way |
| `ChatView` | `RoleField` | one-way |
| `ChatView` | `StateField` | one-way |
| `ColorPicker` | `IsOpen` | two-way |
| `ColorPicker` | `ShowAlpha` | one-way |
| `ColorPicker` | `Swatches` | one-way |
| `ColumnChart` | `ShowValues` | one-way |
| `ColumnChart` | `Stacked` | one-way |
| `ColumnChart` | `XTitle` | one-way |
| `ColumnChart` | `YTitle` | one-way |
| `ComboBox` | `EmptyText` | one-way |
| `ComboBox` | `Filterable` | one-way |
| `ComboBox` | `IsOpen` | two-way |
| `ComboBox` | `TextField` | one-way |
| `ContextMenu` | `Attached` | one-way |
| `ContextMenu` | `IsOpen` | two-way |
| `DataGrid` | `SelectedItems` | two-way |
| `DataGrid` | `SelectionMode` | one-way |
| `DataGrid` | `SelectionUnit` | one-way |
| `DatePicker` | `BlockedDays` | one-way |
| `DatePicker` | `DateFormat` | one-way |
| `DatePicker` | `FirstDayOfWeek` | one-way |
| `DatePicker` | `IsOpen` | two-way |
| `DatePicker` | `Marks` | one-way |
| `DatePicker` | `SelectionMode` | one-way |
| `DatePicker` | `Today` | one-way |
| `Dialog` | `Buttons` | one-way |
| `Dialog` | `IsOpen` | two-way |
| `Dialog` | `Result` | read-only |
| `Dialog` | `Title` | one-way |
| `DialogButton` | `Command` | one-way |
| `DialogButton` | `Content` | one-way |
| `DialogButton` | `Kind` | one-way |
| `DialogButton` | `Result` | one-way |
| `DonutChart` | `CenterText` | one-way |
| `DonutChart` | `Labels` | one-way |
| `DoodleTheme` | `Palette` | one-way |
| `FileUpload` | `AcceptedTypes` | one-way |
| `FileUpload` | `Label` | one-way |
| `FileUpload` | `MaximumCount` | one-way |
| `FileUpload` | `MaximumSize` | one-way |
| `FileUpload` | `UploadCommand` | one-way |
| `GaugeBand` | `From` | one-way |
| `GaugeBand` | `Kind` | one-way |
| `GaugeBand` | `To` | one-way |
| `GridColumn` | `Field` | one-way |
| `GridColumn` | `Format` | one-way |
| `GridColumn` | `Frozen` | one-way |
| `GridColumn` | `Header` | one-way |
| `GridColumn` | `Width` | one-way |
| `LineChart` | `Stacked` | one-way |
| `LineChart` | `XTitle` | one-way |
| `LineChart` | `YTitle` | one-way |
| `LinearGauge` | `Orientation` | one-way |
| `LinearGauge` | `Unit` | one-way |
| `ListView` | `EmptyText` | one-way |
| `ListView` | `GroupField` | one-way |
| `ListView` | `SelectedItems` | two-way |
| `ListView` | `SelectionMode` | one-way |
| `ListView` | `TextField` | one-way |
| `MaskedInput` | `EmptyMark` | one-way |
| `MaskedInput` | `IsComplete` | read-only |
| `MaskedInput` | `Mask` | one-way |
| `MaskedInput` | `MaskedText` | read-only |
| `MenuItem` | `Command` | one-way |
| `MenuItem` | `CommandParameter` | one-way |
| `MenuItem` | `Gesture` | one-way |
| `MenuItem` | `Header` | one-way |
| `MenuItem` | `IsChecked` | two-way |
| `NumericInput` | `NumberFormat` | one-way |
| `NumericInput` | `Precision` | one-way |
| `NumericInput` | `ShowButtons` | one-way |
| `NumericInput` | `Step` | one-way |
| `PieChart` | `Labels` | one-way |
| `Popover` | `Attached` | one-way |
| `Popover` | `IsOpen` | two-way |
| `Popover` | `Placement` | one-way |
| `ProgressBar` | `Label` | one-way |
| `ProgressBar` | `ShowPercent` | one-way |
| `PromptBox` | `Attachments` | one-way |
| `PromptBox` | `IsRunning` | one-way |
| `PromptBox` | `MaximumLines` | one-way |
| `PromptBox` | `SendCommand` | one-way |
| `PromptBox` | `StopCommand` | one-way |
| `PromptBox` | `Text` | two-way |
| `RadialGauge` | `EndAngle` | one-way |
| `RadialGauge` | `StartAngle` | one-way |
| `RadialGauge` | `Unit` | one-way |
| `Skeleton` | `Label` | one-way |
| `SkeletonShape` | `Kind` | one-way |
| `SkeletonShape` | `Lines` | one-way |
| `Slider` | `IsDragging` | read-only |
| `Slider` | `Orientation` | one-way |
| `Slider` | `Step` | one-way |
| `Slider` | `TickSpacing` | one-way |
| `Sparkline` | `Kind` | one-way |
| `Sparkline` | `ShowLast` | one-way |
| `Splitter` | `Orientation` | one-way |
| `Splitter` | `Sizes` | two-way |
| `SplitterPane` | `Collapsible` | one-way |
| `SplitterPane` | `MinimumSize` | one-way |
| `SplitterPane` | `Size` | one-way |
| `StatusLamp` | `Label` | one-way |
| `StatusLamp` | `State` | one-way |
| `Step` | `Blocked` | one-way |
| `Step` | `Header` | one-way |
| `Step` | `Optional` | one-way |
| `Step` | `State` | one-way |
| `Stepper` | `Orientation` | one-way |
| `StreamingText` | `IsStreaming` | one-way |
| `StreamingText` | `Source` | one-way |
| `SuggestionChips` | `Command` | one-way |
| `SuggestionChips` | `Overflow` | one-way |
| `SuggestionChips` | `TextField` | one-way |
| `Tab` | `Header` | one-way |
| `Tabs` | `Closable` | one-way |
| `Tabs` | `Reorderable` | one-way |
| `Tabs` | `TextField` | one-way |
| `ThemeKey` | `Name` | one-way |
| `ThemeKey` | `Value` | one-way |
| `TimePicker` | `HourFormat` | one-way |
| `TimePicker` | `IsOpen` | two-way |
| `TimePicker` | `ShowSeconds` | one-way |
| `TimePicker` | `Step` | one-way |
| `Toast` | `Duration` | one-way |
| `Toast` | `Kind` | one-way |
| `ToastHost` | `MaximumVisible` | one-way |
| `ToastHost` | `Placement` | one-way |
| `TreeView` | `ChildrenField` | one-way |
| `TreeView` | `SelectedItems` | two-way |
| `TreeView` | `SelectionMode` | one-way |
| `TreeView` | `TextField` | one-way |

The attached property `Theming.Density` uses the `Density` set. A `SkeletonShape` inherits `Density` even when used outside a `Skeleton`. Each shape has its own `Lines` count.

A gauge takes ordered `GaugeBand` values as children. On `RadialGauge`, measure angles in degrees clockwise from the top. The defaults of −135 for `StartAngle` and 135 for `EndAngle` give a 270° sweep. For a half circle, use `StartAngle="-90" EndAngle="90"`.

Attach a menu or popover to its target with `ContextMenu.Attached` or `Popover.Attached`. `MenuBar` and `ContextMenu` take `MenuItem` and `MenuSeparator` children. For a submenu, a `MenuItem` takes the same children or a list in `Items`. No other menu type has `Items`. In Rust the proposed types for `Placement` are `PopoverPlacement` for a side and `ToastPlacement` for a corner.

A `Popover` or `Dialog` takes any element as content. Put the buttons in `Dialog.Buttons`. Each `DialogButton.Result` sets the answer for that button. Read `Dialog.Result` to learn how the dialog closed.

Use `IsOpen` when the app can drive a panel. `MenuBar`, `MenuItem`, `Tabs` and `Breadcrumb` handle their own menus or overflow without this property. Escape closes the top panel and returns focus to its owner. After a press outside a drop-down, focus goes to the target of the press, or back to the owner if the target cannot take focus.

Use `Command` for a single command that acts on a pick. Name other commands `<Action>Command`, as in `RetryCommand` and `UploadCommand`. End permission names in `able` or `ible`, as in `Filterable`, `Closable` and `Collapsible`. Name a limit outside the `Scale` set `Maximum` or `Minimum` plus what it limits, as in `MaximumCount`, `MinimumSize` and `MaximumVisible`.

`GridColumn.Field` and a property whose name ends in `Field`, such as `TextField`, name a field of an item in `Items`. The `Field` set and the `Field` key prefix are about form fields instead.

## Events

A change event has the name `<Property>Changed`. Its property must exist on the same type. Raise the event once after the change settles, with the previous value and the final one. Setting a value during construction raises nothing.

`SelectedChanged` differs in what it reports. Raise it once for any change of the selection, including a change to `SelectedItems` alone, with what was added and removed ([#50](https://github.com/wolfware-labs/doodle/issues/50)). Where only one value can be picked, the old one is removed and the new one added.

Each control with `Value` declares `ValueChanged`, and each with `Selected` declares `SelectedChanged`. The shared sets list these events. No other property needs a change event. One gets it when the issue of its control registers the event, as `Popover` does with `IsOpenChanged`. A configuration object such as `ThemeKey` can have a `Value` without a change event. Both gauges and `ProgressBar` declare `ValueChanged` from the start. [#47](https://github.com/wolfware-labs/doodle/issues/47) connects event delivery in a running app.

Name an action with a noun followed by `Picked`, `Edited` or `Removed`. Use `Requested` when the app decides how to respond. For example, `LinkPicked` reports a pick and leaves opening the link to the app.

| Type | Event |
|---|---|
| `Breadcrumb` | `StepPicked` |
| `Popover` | `IsOpenChanged` |
| `PromptBox` | `AttachRequested` |
| `PromptBox` | `AttachmentRemoved` |
| `Splitter` | `SizesChanged` |
| `StreamingText` | `LinkPicked` |
| `SuggestionChips` | `SuggestionPicked` |
| `Tabs` | `CloseRequested` |
| `TreeView` | `ChildrenRequested` |

## Other names

Use the canonical name in declarations and views. The first column supplies suggestions for rejected names. Match the whole name, including case. `MaxValueLabel` and `SelectedItems` are distinct from `MaxValue` and `SelectedItem`.

| Attempted | Canonical |
|---|---|
| `Data` | `Items` |
| `ItemsSource` | `Items` |
| `Max` | `Maximum` |
| `MaxValue` | `Maximum` |
| `Min` | `Minimum` |
| `MinValue` | `Minimum` |
| `SelectedIndex` | `Selected` |
| `SelectedItem` | `Selected` |
| `SelectionChanged` | `SelectedChanged` |

## Exceptions

An exception applies to one type and one name that would otherwise break a rule. Give the reason here and remove the row when the exception no longer applies. An action such as `SuggestionPicked` already follows the naming rule.

| Type | Name | Reason |
|---|---|---|

## Theme key prefixes

Name a key for its control and part, as in `DataGridHeader` or `SliderThumb`. Any control can use its own type name, including one from another crate. A part uses its owning control's prefix. When several controls share a part, use a family listed below. For example, both gauges can use `GaugeNeedle`.

Check each reference against the control that uses the key. Choose the longest eligible prefix followed by an uppercase letter. A prefix alone is incomplete. The table lists which controls and parts may use each family. Declare the key beside the code that draws the part.

Color and look keys share one namespace and the same prefix rule. A color key falls back to a semantic color. For example, `GaugeFill` falls back to `Accent`. A look key derives its value from the shared choices. On a dial, `GaugeForm` selects `Arc` or `Needle`. Both keys belong to the theme. Neither is a gauge property.

To override a key ([#46](https://github.com/wolfware-labs/doodle/issues/46)), put its name in `ThemeKey.Name` and supply a color or one of that look key's allowed values in `ThemeKey.Value`. A `ThemeKey` has no element identity, so its `Name` means only the key.

| Prefix | Member |
|---|---|
| `Chart` | `AreaChart` |
| `Chart` | `BarChart` |
| `Chart` | `ColumnChart` |
| `Chart` | `DonutChart` |
| `Chart` | `LineChart` |
| `Chart` | `PieChart` |
| `Field` | `ColorPicker` |
| `Field` | `ComboBox` |
| `Field` | `DatePicker` |
| `Field` | `MaskedInput` |
| `Field` | `NumericInput` |
| `Field` | `PromptBox` |
| `Field` | `TimePicker` |
| `Focus` | every control |
| `Gauge` | `LinearGauge` |
| `Gauge` | `RadialGauge` |
| `Menu` | `ContextMenu` |
| `Menu` | `MenuBar` |
| `Menu` | `MenuItem` |
| `Menu` | `MenuSeparator` |
| `State` | every control |
| `Toast` | `ToastHost` |

A control that opens a panel uses its prefix plus `Popup`. The keys are `ComboBoxPopup`, `DatePickerPopup`, `TimePickerPopup`, `ColorPickerPopup`, `MenuPopup`, `TabsPopup` and `BreadcrumbPopup`. For the panel itself use `PopoverPanel`, `DialogPanel` or `ToastPanel`.

## Changing the vocabulary

Update this document and the code in the same pull request. Once the catalog exists, update it in that pull request too. Catalog descriptions come from doc comments ([#102](https://github.com/wolfware-labs/doodle/issues/102)).

Keep the table headings and columns stable. The comparison in [#37](https://github.com/wolfware-labs/doodle/issues/37) checks the shared vocabulary (including `Look`), other names and prefix families in both directions from the start. For each registered type, it also checks the type and its properties and events in both directions, including shared names. It compares `Binding` for the shared names only, because Artic's type information has no binding direction. [#47](https://github.com/wolfware-labs/doodle/issues/47) tests how bindings behave on controls. Review checks the column in the other rows, read-only ones included. The rows of a type that does not exist yet are a draft. Review them with the issue that adds the type. Its first pull request may change them.

Check set membership first. Reuse a property group when its types match. Artic's property derive rejects generic structs, so declare a property directly under the same name when its type differs. Each control declares its own events.

The group check covers `Scale`, `Value`, `Density`, `Items` and `Selected`. Only `Items` and `Selected` get their groups later, in [#49](https://github.com/wolfware-labs/doodle/issues/49) and [#50](https://github.com/wolfware-labs/doodle/issues/50). Export each group from the root of `doodle-core` as `<Set>Group`, such as `ItemsGroup`, because the check finds it by that name. `Field`, `ItemTemplate` and `Look` are separate vocabulary sets.

Start with the members each type's first issue registers. Add rows for later features, including new parts and shared sets, when the code registers them.

- [#73](https://github.com/wolfware-labs/doodle/issues/73) adds `Droppable` to `FileUpload`.
- [#77](https://github.com/wolfware-labs/doodle/issues/77) adds `GroupField` and the `CellEdited` event to `DataGrid`. It adds `Sortable`, `Filterable` and `Editable` to `GridColumn`, along with template content.
- [#78](https://github.com/wolfware-labs/doodle/issues/78) adds `Items` and `YField` to the charts. The paired chart types also gain `XField`. A `Sparkline` uses the item index.
- [#79](https://github.com/wolfware-labs/doodle/issues/79) adds `Legend` and `ShowTooltip` to the paired charts. The tooltip uses `ChartTooltip`. Only `LineChart`, `AreaChart`, `BarChart` and `ColumnChart` gain `Zoom`.
- [#90](https://github.com/wolfware-labs/doodle/issues/90) adds `IsIndeterminate` to `ProgressBar` and `Shimmer` to `Skeleton`.

The build checks in [#80](https://github.com/wolfware-labs/doodle/issues/80) use existing field names. Text selection in [#96](https://github.com/wolfware-labs/doodle/issues/96) adds no property.

## Control checklist

Before closing a control issue, check each item.

1. Use the vocabulary. Give every public item a doc comment and a sample that compiles.
2. Capture 10 golden images per control ([#103](https://github.com/wolfware-labs/doodle/issues/103)). Combine states or kinds that fit in one picture. Use `Modern` at `Comfortable` with each of `Daylight`, `Midnight`, `ControlRoom` and `Soft`, then `Modern` with `Daylight` at `Compact` and at `Touch`. Add `Instrument` / `ControlRoom` / `Touch`, `Friendly` / `Soft` / `Comfortable`, `Technical` / `Midnight` / `Compact` and `Classic` / `Daylight` / `Compact`. For interactive controls add one image each for hover, focus, pressed and disabled in `Modern` / `Daylight` / `Comfortable` ([#48](https://github.com/wolfware-labs/doodle/issues/48)), for 14 images in all. Add one test that changing the palette does not lay the control out again.
3. Check the accessibility node's role, name, value and state. Put essential words in the name or description because a screen reader on Linux gets no text value. Keep numeric ranges and readings in their own fields. Listen for the lamp's label and state, the gauge's unit and active band, and the progress percentage. A busy `Skeleton` speaks once. Its shapes and an explicitly decorative `Sparkline` stay silent. Operate interactive controls using the keyboard alone.
4. Write tests first, benchmark each runtime path and leave no surviving mutant on the diff.
5. Include the control in the gallery and the catalog. [#32](https://github.com/wolfware-labs/doodle/issues/32) and [#38](https://github.com/wolfware-labs/doodle/issues/38) add controls merged before those issues.
6. Pass the conformance kit. [#39](https://github.com/wolfware-labs/doodle/issues/39) checks controls merged before it. If a sample needs an Artic feature that is still missing, list the sample with a link to the blocking issue. The control issue can close while that sample waits.
