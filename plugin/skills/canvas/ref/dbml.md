# `.dbml` — database diagrams

Standard DBML: `Table name [headercolor: #hex] { col type [pk, not null, unique, ref: > t.col,
note: '…'] }`, `Ref: a.col > b.col` (`>` many-to-one, `<` one-to-many, `-` one-to-one, `<>`
many-to-many), `Enum`, `TableGroup name [color: #hex] { t1 t2 }`. Only the columns that matter.
