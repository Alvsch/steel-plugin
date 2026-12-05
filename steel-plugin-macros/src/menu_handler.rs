use proc_macro2::TokenStream;
use quote::quote;
use syn::{Error, ItemFn, ReturnType, spanned::Spanned};

pub(crate) fn expand(item: ItemFn) -> TokenStream {
    if let Some(asyncness) = item.sig.asyncness.as_ref() {
        return Error::new(asyncness.span(), "menu handler must not be async").to_compile_error();
    }
    if item.sig.inputs.len() != 1 {
        return Error::new(
            item.sig.inputs.span(),
            "menu handler must take exactly one MenuClick argument",
        )
        .to_compile_error();
    }
    if matches!(item.sig.output, ReturnType::Default) {
        return Error::new(
            item.sig.output.span(),
            "menu handler must return ClickOutcome",
        )
        .to_compile_error();
    }

    let name = &item.sig.ident;
    let export = crate::sdk_path::sdk_export_path();
    quote! {
        #item

        #export::submit! {
            #export::MenuClickHandler {
                function: #name,
            }
        }
    }
}
