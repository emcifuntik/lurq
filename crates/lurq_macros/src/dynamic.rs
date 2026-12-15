//! `#[lurq_macros::dynamic_table]` on lurq's `NodeUpdate` trait: the modifiers a binding sets by name (`lurq::dynamic`,
//! design/js-bindings.md §3.2), generated from the trait itself, so that a modifier added to lurq reaches JavaScript and
//! its typings in the same change.
//!
//! Each method taking `&mut self` is a modifier of its name. Its value is read by the types of its parameters:
//!
//! - `T` and `impl Into<T>`: `T`'s `lurq::dynamic::FromDyn`;
//! - `impl IntoIterator<Item: Into<Arc<str>>>`: a list of strings;
//! - `impl Fn(S) -> S` and `impl FnOnce(S) -> S`: an `S`, the function's answer;
//! - `impl IntoXxxHandler`: a function, by `lurq::dynamic::handlers::IntoXxxHandler`;
//! - `&str`: a string;
//! - none: `true` applies it;
//! - more than one: a list of them, in order.
//!
//! A type with no conversion is a compile error: a method is left out with `#[dynamic(skip = "why")]`, or applied by a
//! function of its own with `#[dynamic(apply = path, ty = expr)]` (`path(node, arg) -> Result<(), DynError>`).

use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{
  spanned::Spanned, Attribute, Expr, FnArg, GenericArgument, ItemTrait, Lit, Meta, PathArguments, ReturnType,
  TraitItem, Type, TypeParamBound,
};

enum Param {
  /// `T` or `impl Into<T>`.
  Value(Type),
  Strings,
  /// `impl Fn(S) -> S`: an `S` given back.
  Answer(Type),
  Handler(syn::Ident),
  Str,
}

enum Plan {
  Skip,
  Apply { path: syn::Path, ty: Box<Expr> },
  Generated,
}

fn plan_of(attributes: &mut Vec<Attribute>) -> syn::Result<Plan> {
  let mut plan = Plan::Generated;
  let mut kept = Vec::new();
  for attribute in attributes.drain(..) {
    if !attribute.path().is_ident("dynamic") {
      kept.push(attribute);
      continue;
    }
    let mut path = None;
    let mut ty = None;
    let mut skip = false;
    attribute.parse_nested_meta(|meta| {
      if meta.path.is_ident("skip") {
        skip = true;
        if meta.input.peek(syn::Token![=]) {
          let _: Lit = meta.value()?.parse()?;
        }
      } else if meta.path.is_ident("apply") {
        path = Some(meta.value()?.parse::<syn::Path>()?);
      } else if meta.path.is_ident("ty") {
        ty = Some(meta.value()?.parse::<Expr>()?);
      } else {
        return Err(meta.error("#[dynamic] takes skip, or apply and ty"));
      }
      Ok(())
    })?;
    plan = if skip {
      Plan::Skip
    } else {
      match (path, ty) {
        (Some(path), Some(ty)) => Plan::Apply { path, ty: Box::new(ty) },
        _ => {
          return Err(syn::Error::new(
            attribute.span(),
            "#[dynamic(apply = .., ty = ..)] takes both",
          ))
        }
      }
    };
  }
  *attributes = kept;
  Ok(plan)
}

/// The doc comment's first paragraph, joined.
fn doc_of(attributes: &[Attribute]) -> Option<String> {
  let mut lines = Vec::new();
  for attribute in attributes {
    let Meta::NameValue(pair) = &attribute.meta else {
      continue;
    };
    if !pair.path.is_ident("doc") {
      continue;
    }
    let Expr::Lit(literal) = &pair.value else { continue };
    let Lit::Str(text) = &literal.lit else { continue };
    let line = text.value().trim().to_owned();
    if line.is_empty() && !lines.is_empty() {
      break;
    }
    if !line.is_empty() {
      lines.push(line);
    }
  }
  (!lines.is_empty()).then(|| lines.join(" "))
}

fn param_of(ty: &Type) -> syn::Result<Param> {
  match ty {
    Type::Reference(reference) => {
      if let Type::Path(path) = &*reference.elem {
        if path.path.is_ident("str") {
          return Ok(Param::Str);
        }
      }
      Err(syn::Error::new(
        ty.span(),
        "#[dynamic_table] reads &str alone of references",
      ))
    }
    Type::ImplTrait(bounds) => {
      for bound in &bounds.bounds {
        let TypeParamBound::Trait(bound) = bound else { continue };
        let Some(last) = bound.path.segments.last() else {
          continue;
        };
        let name = last.ident.to_string();
        match (name.as_str(), &last.arguments) {
          ("Into", PathArguments::AngleBracketed(arguments)) => {
            if let Some(GenericArgument::Type(inner)) = arguments.args.first() {
              return Ok(Param::Value(inner.clone()));
            }
          }
          ("IntoIterator", _) => return Ok(Param::Strings),
          ("Fn" | "FnOnce" | "FnMut", PathArguments::Parenthesized(arguments)) => {
            if let (Some(input), ReturnType::Type(_, _)) = (arguments.inputs.first(), &arguments.output) {
              return Ok(Param::Answer(input.clone()));
            }
          }
          (handler, _) if handler.starts_with("Into") && handler.ends_with("Handler") => {
            return Ok(Param::Handler(last.ident.clone()));
          }
          _ => {}
        }
      }
      Err(syn::Error::new(
        ty.span(),
        "#[dynamic_table] does not read this parameter: #[dynamic(skip)] or #[dynamic(apply = .., ty = ..)]",
      ))
    }
    ty => Ok(Param::Value(ty.clone())),
  }
}

/// The type a parameter's value is, and the code that reads it from `arg` into `value`.
fn read(param: &Param, arg: &syn::Ident, value: &syn::Ident) -> (TokenStream, TokenStream) {
  match param {
    Param::Value(ty) => (
      quote!(<#ty as crate::dynamic::FromDyn>::TY),
      quote!(let #value = <#ty as crate::dynamic::FromDyn>::from_dyn(#arg)?;),
    ),
    Param::Strings => (
      quote!(<::std::vec::Vec<::std::sync::Arc<str>> as crate::dynamic::FromDyn>::TY),
      quote!(let #value = <::std::vec::Vec<::std::sync::Arc<str>> as crate::dynamic::FromDyn>::from_dyn(#arg)?;),
    ),
    Param::Answer(ty) => (
      quote!(<#ty as crate::dynamic::FromDyn>::TY),
      quote! {
        let #value = {
          let answer = <#ty as crate::dynamic::FromDyn>::from_dyn(#arg)?;
          move |_| ::std::clone::Clone::clone(&answer)
        };
      },
    ),
    Param::Handler(handler) => (
      quote!(crate::dynamic::handlers::types::#handler),
      quote!(let #value = crate::dynamic::handlers::#handler(#arg)?;),
    ),
    Param::Str => (
      quote!(crate::dynamic::DynType::String),
      quote!(let #value = <::std::sync::Arc<str> as crate::dynamic::FromDyn>::from_dyn(#arg)?;),
    ),
  }
}

pub fn expand(mut item: ItemTrait) -> syn::Result<TokenStream> {
  let trait_name = item.ident.clone();
  let mut entries = Vec::new();
  let mut arms = Vec::new();
  for trait_item in &mut item.items {
    let TraitItem::Fn(function) = trait_item else { continue };
    let plan = plan_of(&mut function.attrs)?;
    let is_modifier =
      matches!(function.sig.inputs.first(), Some(FnArg::Receiver(receiver)) if receiver.mutability.is_some());
    if matches!(plan, Plan::Skip) || !is_modifier {
      continue;
    }
    let cfgs: Vec<&Attribute> = function
      .attrs
      .iter()
      .filter(|attribute| attribute.path().is_ident("cfg"))
      .collect();
    let method = &function.sig.ident;
    let name = method.to_string();
    let doc = doc_of(&function.attrs).unwrap_or_else(|| format!("The node's `{name}`."));
    let (ty, body) = match plan {
      Plan::Apply { path, ty } => (quote!(#ty), quote!(#path(node, arg)?;)),
      _ => {
        let params: Vec<Param> = function
          .sig
          .inputs
          .iter()
          .skip(1)
          .map(|input| match input {
            FnArg::Typed(typed) => param_of(&typed.ty),
            FnArg::Receiver(receiver) => Err(syn::Error::new(receiver.span(), "one receiver")),
          })
          .collect::<syn::Result<_>>()?;
        match params.len() {
          0 => (
            quote!(crate::dynamic::DynType::Bool),
            quote! {
              if arg.bool()? {
                #trait_name::#method(node);
              }
            },
          ),
          1 => {
            let value = format_ident!("value");
            let arg_ident = format_ident!("arg");
            let (ty, read) = read(&params[0], &arg_ident, &value);
            let pass = match &params[0] {
              Param::Str => quote!(&*#value),
              _ => quote!(#value),
            };
            (ty, quote! { #read #trait_name::#method(node, #pass); })
          }
          count => {
            let mut types = Vec::new();
            let mut reads = Vec::new();
            let mut passes = Vec::new();
            for (index, param) in params.iter().enumerate() {
              let part = format_ident!("part{index}");
              let value = format_ident!("value{index}");
              let (ty, read) = read(param, &part, &value);
              types.push(ty);
              reads.push(quote! {
                let #part = parts.next().expect("parts gives as many as asked");
                #read
              });
              passes.push(match param {
                Param::Str => quote!(&*#value),
                _ => quote!(#value),
              });
            }
            (
              quote!(crate::dynamic::DynType::Args(::std::boxed::Box::leak(
                ::std::vec![#(#types),*].into_boxed_slice()
              ))),
              quote! {
                let mut parts = crate::dynamic::Arg::parts(arg, #count)?.into_iter();
                #(#reads)*
                #trait_name::#method(node, #(#passes),*);
              },
            )
          }
        }
      }
    };
    entries.push(quote! {
      #(#cfgs)*
      table.push(crate::dynamic::Property { name: #name, ty: #ty, doc: #doc });
    });
    arms.push(quote! {
      #(#cfgs)*
      #name => {
        let arg = crate::dynamic::Arg::new(#name, value);
        Some((|| -> ::std::result::Result<(), crate::dynamic::DynError> {
          #body
          Ok(())
        })())
      }
    });
  }
  let module = format_ident!("{}_dynamic", to_snake(&trait_name.to_string()));
  Ok(quote! {
    #item

    /// The modifiers of [`#trait_name`] a binding sets by name: generated by `#[lurq_macros::dynamic_table]`.
    #[cfg(feature = "dynamic")]
    #[allow(clippy::all, unused_imports, unused_mut, unused_variables, non_snake_case)]
    pub(crate) mod #module {
      use super::*;

      /// Every modifier, its name, the type of its value and its documentation.
      pub(crate) fn table() -> &'static [crate::dynamic::Property] {
        static TABLE: ::std::sync::OnceLock<::std::vec::Vec<crate::dynamic::Property>> = ::std::sync::OnceLock::new();
        TABLE.get_or_init(|| {
          let mut table = ::std::vec::Vec::new();
          #(#entries)*
          table
        })
      }

      /// Sets the modifier `name` of `node` to `value`; `None` for a name that is no modifier of it.
      pub(crate) fn apply(
        node: &mut crate::node::Node,
        name: &str,
        value: crate::dynamic::DynValue,
      ) -> ::std::option::Option<::std::result::Result<(), crate::dynamic::DynError>> {
        match name {
          #(#arms)*
          _ => None,
        }
      }
    }
  })
}

fn to_snake(name: &str) -> String {
  let mut snake = String::new();
  for (index, letter) in name.chars().enumerate() {
    if letter.is_uppercase() && index > 0 {
      snake.push('_');
    }
    snake.extend(letter.to_lowercase());
  }
  snake
}
