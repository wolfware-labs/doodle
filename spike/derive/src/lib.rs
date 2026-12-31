use proc_macro::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Fields, Type, parse_macro_input};

#[proc_macro_derive(Record)]
pub fn derive_record(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let name = input.ident;
    let Data::Struct(data) = input.data else {
        return syn::Error::new_spanned(name, "expected a struct")
            .into_compile_error()
            .into();
    };
    let Fields::Named(fields) = data.fields else {
        return syn::Error::new_spanned(name, "expected named fields")
            .into_compile_error()
            .into();
    };
    let mut columns = Vec::new();
    let mut names = std::collections::BTreeSet::new();
    for field in fields.named {
        let ident = field.ident.unwrap();
        let label: String = ident
            .to_string()
            .split('_')
            .map(|word| {
                let mut chars = word.chars();
                let mut part = String::new();
                if let Some(c) = chars.next() {
                    part.push(c.to_ascii_uppercase());
                }
                part.push_str(chars.as_str());
                part
            })
            .collect();
        if label.is_empty() || !names.insert(label.clone()) {
            return syn::Error::new_spanned(ident, "empty or duplicate view name")
                .into_compile_error()
                .into();
        }
        columns.push(match &field.ty {
            Type::Path(t) if t.qself.is_none() && t.path.is_ident("f64") => {
                quote!(Column::number(#label, |r: &#name| Some(r.#ident)))
            }
            Type::Path(t) if t.qself.is_none() && t.path.is_ident("String") => {
                quote!(Column::text(#label, |r: &#name| r.#ident.as_str()))
            }
            _ => {
                return syn::Error::new_spanned(&field.ty, "spike supports f64 and String")
                    .into_compile_error()
                    .into();
            }
        });
    }
    quote! {
        impl Record for #name {
            fn columns() -> &'static [Column<Self>] {
                const COLUMNS: &[Column<#name>] = &[#(#columns),*];
                COLUMNS
            }
        }
    }
    .into()
}
