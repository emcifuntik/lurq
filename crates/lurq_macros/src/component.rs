//! `#[lurq_macros::dynamic_component]` on the builder `impl` of a `lurq::ui` component: the component as an element a
//! binding builds by name (`lurq::dynamic`, design/js-bindings.md §3.2), generated from its own constructor and
//! setters, so that a setter added to it reaches JavaScript in the same change.
//!
//! `new`'s parameters are props the component needs; each `pub fn x(self, ..) -> Self` is a prop of its name. What a
//! parameter is read as is told by its type, as `dynamic_table` tells it, and whether lurq has a conversion for it is
//! found out where the code is compiled (`lurq::dynamic::probe`): a setter whose parameters lurq cannot read is left
//! out of the table, and comes in by itself once a conversion is written. A component whose `new` cannot be read is
//! left out whole. `children(impl IntoIterator<Item = impl Into<Element>>)` or `child(impl Into<Element>)` takes the
//! element's children; without, a `label`, `text`, `title`, `content` or `message` of `new` takes its text children.

use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{
  spanned::Spanned, Attribute, Expr, FnArg, GenericArgument, ImplItem, ImplItemFn, ItemImpl, Lit, Meta, Pat,
  PathArguments, ReturnType, Type, TypeParamBound,
};

enum Param {
  /// Read by the type's `FromDyn`; passed by reference when `by_ref`.
  Value { ty: Type, by_ref: bool },
  /// `&[T]`: read as a `Vec<T>`, passed as a slice of it.
  Slice(Type),
  /// `Option<&str>`.
  OptStr,
  /// `&[&str]`.
  StrSlice,
  /// `impl IntoIterator<Item = (A, B)>` where `A` or `B` is `&str`: read as pairs, the texts lent for the call.
  Pairs { first: Option<Type>, second: Option<Type> },
  /// `&str`.
  Str,
  /// `impl FnOnce(S) -> S`: an `S`, given back.
  Answer(Type),
  /// `impl Fn(X) -> X`: props a binding gives, put on each `X` lurq makes (`find_bar_with`).
  With(Type),
  /// `impl IntoXxxHandler`.
  Handler(syn::Ident),
  /// `impl Fn(A, ..) [-> R]`: a function of the binding's, called with the arguments.
  Callback { args: Vec<Type>, ret: Option<Type> },
}

fn is_self(ty: &ReturnType) -> bool {
  matches!(ty, ReturnType::Type(_, ty) if matches!(&**ty, Type::Path(path) if path.path.is_ident("Self")))
}

fn element_items(arguments: &PathArguments) -> Option<Type> {
  let PathArguments::AngleBracketed(arguments) = arguments else {
    return None;
  };
  for argument in &arguments.args {
    if let GenericArgument::AssocType(item) = argument {
      if item.ident == "Item" {
        return Some(item.ty.clone());
      }
    }
  }
  None
}

fn is_str_ref(ty: &Type) -> bool {
  matches!(ty, Type::Reference(reference) if matches!(&*reference.elem, Type::Path(path) if path.path.is_ident("str")))
}

/// `Option<&str>`.
fn is_option_str(ty: &Type) -> bool {
  let Type::Path(path) = ty else { return false };
  let Some(last) = path.path.segments.last() else {
    return false;
  };
  if last.ident != "Option" {
    return false;
  }
  let PathArguments::AngleBracketed(arguments) = &last.arguments else {
    return false;
  };
  matches!(arguments.args.first(), Some(GenericArgument::Type(inner)) if is_str_ref(inner))
}

fn param_of(ty: &Type) -> Option<Param> {
  if is_option_str(ty) {
    return Some(Param::OptStr);
  }
  match ty {
    Type::Reference(reference) => match &*reference.elem {
      Type::Path(path) if path.path.is_ident("str") => Some(Param::Str),
      Type::Slice(slice) if is_str_ref(&slice.elem) => Some(Param::StrSlice),
      Type::Slice(slice) => Some(Param::Slice((*slice.elem).clone())),
      elem => Some(Param::Value {
        ty: elem.clone(),
        by_ref: true,
      }),
    },
    Type::ImplTrait(bounds) => {
      for bound in &bounds.bounds {
        let TypeParamBound::Trait(bound) = bound else { continue };
        let last = bound.path.segments.last()?;
        let name = last.ident.to_string();
        match (name.as_str(), &last.arguments) {
          ("Into", PathArguments::AngleBracketed(arguments)) => {
            if let Some(GenericArgument::Type(inner)) = arguments.args.first() {
              return Some(Param::Value {
                ty: inner.clone(),
                by_ref: false,
              });
            }
          }
          ("AsRef", PathArguments::AngleBracketed(arguments)) if matches!(arguments.args.first(), Some(GenericArgument::Type(Type::Path(path))) if path.path.is_ident("str")) =>
          {
            return Some(Param::Value {
              ty: syn::parse_quote!(::std::sync::Arc<str>),
              by_ref: false,
            });
          }
          // Any value: a binding's data (a drag's payload).
          ("Any", _) => {
            return Some(Param::Value {
              ty: syn::parse_quote!(crate::dynamic::DynData),
              by_ref: false,
            });
          }
          ("Display" | "ToString", _) => {
            return Some(Param::Value {
              ty: syn::parse_quote!(::std::sync::Arc<str>),
              by_ref: false,
            });
          }
          ("IntoIterator", arguments) => {
            let item = element_items(arguments)?;
            // Pairs with a text: `(&str, V)`, `(&str, &str)`.
            if let Type::Tuple(tuple) = &item {
              if tuple.elems.len() == 2 && tuple.elems.iter().any(is_str_ref) {
                let side = |ty: &Type| -> Option<Option<Type>> {
                  if is_str_ref(ty) {
                    Some(None)
                  } else {
                    match param_of(ty)? {
                      Param::Value { ty, .. } => Some(Some(ty)),
                      _ => None,
                    }
                  }
                };
                return Some(Param::Pairs {
                  first: side(&tuple.elems[0])?,
                  second: side(&tuple.elems[1])?,
                });
              }
            }
            // `impl Into<Element>` items, or items of a type.
            let item = match &item {
              Type::ImplTrait(inner) => match param_of(&Type::ImplTrait(inner.clone()))? {
                Param::Value { ty, .. } => ty,
                _ => return None,
              },
              Type::Path(_) => item,
              // Pairs of values: `(T, RadioCard)`, each side read by its type.
              Type::Tuple(tuple) if tuple.elems.len() == 2 => {
                let side = |ty: &Type| match param_of(ty)? {
                  Param::Value { ty, .. } => Some(ty),
                  _ => None,
                };
                let (first, second) = (side(&tuple.elems[0])?, side(&tuple.elems[1])?);
                syn::parse_quote!((#first, #second))
              }
              _ => return None,
            };
            return Some(Param::Value {
              ty: syn::parse_quote!(::std::vec::Vec<#item>),
              by_ref: false,
            });
          }
          ("FnOnce", PathArguments::Parenthesized(arguments)) => {
            let (Some(input), ReturnType::Type(_, output)) = (arguments.inputs.first(), &arguments.output) else {
              return None;
            };
            return (quote!(#input).to_string() == quote!(#output).to_string()).then(|| Param::Answer(input.clone()));
          }
          ("Fn", PathArguments::Parenthesized(arguments))
            if arguments.inputs.len() == 1
              && matches!(&arguments.output, ReturnType::Type(_, output) if quote!(#output).to_string() == {
                let input = &arguments.inputs[0];
                quote!(#input).to_string()
              }) =>
          {
            return Some(Param::With(arguments.inputs[0].clone()));
          }
          ("Fn" | "FnMut", PathArguments::Parenthesized(arguments)) => {
            return Some(Param::Callback {
              args: arguments.inputs.iter().cloned().collect(),
              ret: match &arguments.output {
                ReturnType::Default => None,
                ReturnType::Type(_, ty) => Some((**ty).clone()),
              },
            });
          }
          (handler, _) if handler.starts_with("Into") && handler.ends_with("Handler") => {
            return Some(Param::Handler(last.ident.clone()));
          }
          _ => {}
        }
      }
      None
    }
    Type::Path(_) | Type::Tuple(_) => Some(Param::Value {
      ty: ty.clone(),
      by_ref: false,
    }),
    _ => None,
  }
}

/// The type a parameter's value is (`Option<DynType>`: `None` where lurq cannot read it), and the code that reads it
/// from `arg` into `value`.
fn read(param: &Param, arg: &syn::Ident, value: &syn::Ident, prop: &str) -> (TokenStream, TokenStream, TokenStream) {
  match param {
    Param::Value { ty, by_ref } => (
      quote!((&crate::dynamic::probe::Probe::<#ty>::new()).ty()),
      quote!(let #value = (&crate::dynamic::probe::Probe::<#ty>::new()).read(#arg)?;),
      if *by_ref { quote!(&#value) } else { quote!(#value) },
    ),
    Param::Str => (
      quote!(::std::option::Option::Some(crate::dynamic::DynType::String)),
      quote!(let #value = <::std::sync::Arc<str> as crate::dynamic::FromDyn>::from_dyn(#arg)?;),
      quote!(&*#value),
    ),
    Param::OptStr => (
      quote!(::std::option::Option::Some(crate::dynamic::DynType::String)),
      quote!(let #value = <::std::option::Option<::std::sync::Arc<str>> as crate::dynamic::FromDyn>::from_dyn(#arg)?;),
      quote!(#value.as_deref()),
    ),
    Param::StrSlice => (
      quote!(::std::option::Option::Some(crate::dynamic::DynType::Strings)),
      quote!(let #value = <::std::vec::Vec<::std::sync::Arc<str>> as crate::dynamic::FromDyn>::from_dyn(#arg)?;),
      quote!(&#value.iter().map(|text| &**text).collect::<::std::vec::Vec<&str>>()),
    ),
    Param::Pairs { first, second } => {
      let a = first
        .clone()
        .unwrap_or_else(|| syn::parse_quote!(::std::sync::Arc<str>));
      let b = second
        .clone()
        .unwrap_or_else(|| syn::parse_quote!(::std::sync::Arc<str>));
      let lend_a = if first.is_none() {
        quote!(#value.0.iter().map(|text| &**text))
      } else {
        quote!(#value.0.into_iter())
      };
      let lend_b = if second.is_none() {
        quote!(#value.1.iter().map(|text| &**text))
      } else {
        quote!(#value.1.into_iter())
      };
      (
        quote!((&crate::dynamic::probe::Probe::<::std::vec::Vec<(#a, #b)>>::new()).ty()),
        quote! {
          let #value: (::std::vec::Vec<#a>, ::std::vec::Vec<#b>) =
            (&crate::dynamic::probe::Probe::<::std::vec::Vec<(#a, #b)>>::new()).read(#arg)?.into_iter().unzip();
        },
        quote!(#lend_a.zip(#lend_b)),
      )
    }
    Param::Slice(item) => (
      quote!((&crate::dynamic::probe::Probe::<::std::vec::Vec<#item>>::new()).ty()),
      quote!(let #value = (&crate::dynamic::probe::Probe::<::std::vec::Vec<#item>>::new()).read(#arg)?;),
      quote!(&#value[..]),
    ),
    Param::Answer(ty) => (
      quote!((&crate::dynamic::probe::Probe::<#ty>::new()).ty()),
      quote! {
        let #value = {
          let answer = (&crate::dynamic::probe::Probe::<#ty>::new()).read(#arg)?;
          move |_| answer
        };
      },
      quote!(#value),
    ),
    Param::With(ty) => (
      quote!((&crate::dynamic::probe::Probe::<#ty>::new()).applies()),
      quote!(let #value = (&crate::dynamic::probe::Probe::<#ty>::new()).with(#arg)?;),
      quote!(move |given: #ty| (#value)(given)),
    ),
    Param::Handler(handler) => (
      quote!(::std::option::Option::Some(crate::dynamic::handlers::types::#handler)),
      quote!(let #value = crate::dynamic::handlers::#handler(#arg)?;),
      quote!(#value),
    ),
    Param::Callback { args, ret } => {
      let names: Vec<syn::Ident> = (0..args.len()).map(|index| format_ident!("given{index}")).collect();
      // A `&mut Ctx` the function is given is lurq's, for a page built in a component of its own: a binding's
      // function builds its elements without it.
      let is_ctx = |ty: &Type| {
        matches!(ty, Type::Reference(reference) if reference.mutability.is_some()
          && matches!(&*reference.elem, Type::Path(path) if path.path.segments.last().is_some_and(|last| last.ident == "Ctx")))
      };
      let told_args: Vec<(&Type, &syn::Ident)> = args.iter().zip(&names).filter(|(ty, _)| !is_ctx(ty)).collect();
      let tells: Vec<TokenStream> = told_args
        .iter()
        .map(|(ty, _)| quote!((&crate::dynamic::probe::Probe::<#ty>::new()).tells()))
        .collect();
      let told: Vec<TokenStream> = told_args
        .iter()
        .map(|(ty, name)| quote!((&crate::dynamic::probe::Probe::<#ty>::new()).tell(&#name)))
        .collect();
      let value_told = match told_args.len() {
        0 => quote!(crate::dynamic::DynValue::Null),
        1 => quote!(#(#told)*),
        _ => quote!(crate::dynamic::DynValue::Array(::std::vec![#(#told),*])),
      };
      let (answers, answer) = match ret {
        None => (quote!(true), quote!(let _ = answer;)),
        Some(ty) => (
          quote!((&&crate::dynamic::probe::Probe::<#ty>::new()).answers()),
          quote!((&&crate::dynamic::probe::Probe::<#ty>::new()).answer(answer, #prop)),
        ),
      };
      let params = args.iter().zip(&names).map(|(ty, name)| quote!(#name: #ty));
      (
        quote! {{
          let tells: ::std::vec::Vec<::std::option::Option<crate::dynamic::DynType>> = ::std::vec![#(#tells),*];
          if #answers && tells.iter().all(::std::option::Option::is_some) {
            let args: ::std::vec::Vec<crate::dynamic::DynType> = tells.into_iter().flatten().collect();
            ::std::option::Option::Some(crate::dynamic::DynType::Handler(crate::dynamic::EventKind::Values(
              ::std::boxed::Box::leak(args.into_boxed_slice()),
            )))
          } else {
            ::std::option::Option::None
          }
        }},
        quote! {
          let #value = {
            let callback = #arg.callback()?;
            move |#(#params),*| {
              let answer = callback.call(#value_told);
              #answer
            }
          };
        },
        quote!(#value),
      )
    }
  }
}

fn doc_of(attributes: &[Attribute]) -> String {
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
  lines.join(" ")
}

struct Setter {
  method: syn::Ident,
  name: String,
  doc: String,
  params: Vec<Param>,
  cfgs: Vec<Attribute>,
}

const NOT_PROPS: [&str; 8] = ["key", "build", "mount", "rules", "force", "part", "theme", "locale"];
const TEXT_PARAMS: [&str; 5] = ["label", "text", "title", "content", "message"];

/// A `pub fn x(self, ..) -> Self` that is a prop of a component, whether or not it is read.
fn is_setter_shaped(function: &ImplItemFn) -> bool {
  matches!(function.vis, syn::Visibility::Public(_))
    && matches!(function.sig.inputs.first(), Some(FnArg::Receiver(receiver)) if receiver.reference.is_none())
    && is_self(&function.sig.output)
    && !NOT_PROPS.contains(&function.sig.ident.to_string().as_str())
}

/// What each type parameter of a function stands for: `S: Into<X>` is `X`, `S: AsRef<str>` is `Arc<str>`. `None`
/// where one is anything else.
fn generics_of(generics: &syn::Generics, concrete: &[(syn::Ident, Type)]) -> Option<Vec<(syn::Ident, Type)>> {
  let mut map = Vec::new();
  for param in &generics.params {
    let param = match param {
      syn::GenericParam::Type(param) => param,
      // A lifetime is the borrow's: the values are the generated code's own.
      syn::GenericParam::Lifetime(_) => continue,
      syn::GenericParam::Const(_) => return None,
    };
    let mut bounds: Vec<&TypeParamBound> = param.bounds.iter().collect();
    if let Some(clause) = &generics.where_clause {
      for predicate in &clause.predicates {
        if let syn::WherePredicate::Type(predicate) = predicate {
          if matches!(&predicate.bounded_ty, Type::Path(path) if path.path.is_ident(&param.ident)) {
            bounds.extend(predicate.bounds.iter());
          }
        }
      }
    }
    if let Some((_, ty)) = concrete.iter().find(|(ident, _)| *ident == param.ident) {
      map.push((param.ident.clone(), ty.clone()));
      continue;
    }
    let mut stands_for = None;
    for bound in bounds {
      let TypeParamBound::Trait(bound) = bound else { continue };
      let last = bound.path.segments.last()?;
      match (last.ident.to_string().as_str(), &last.arguments) {
        ("Into", PathArguments::AngleBracketed(arguments)) => {
          if let Some(GenericArgument::Type(inner)) = arguments.args.first() {
            stands_for = Some(inner.clone());
          }
        }
        ("AsRef", _) => stands_for = Some(syn::parse_quote!(::std::sync::Arc<str>)),
        ("IntoIterator", arguments) => {
          let item = element_items(arguments)?;
          stands_for = Some(syn::parse_quote!(::std::vec::Vec<#item>));
        }
        ("Send" | "Sync" | "Clone" | "Debug", _) => {}
        _ => return None,
      }
    }
    map.push((param.ident.clone(), stands_for?));
  }
  Some(map)
}

/// `ty` with each type parameter put in place of what it stands for.
fn substitute(ty: &Type, map: &[(syn::Ident, Type)]) -> Type {
  let mut ty = ty.clone();
  substitute_in(&mut ty, map);
  ty
}

thread_local! {
  /// The trait each of the impl's type parameters is bound by, while a block is expanded: what `M::Value` is
  /// qualified by (`<OneSelected as RowSelection<T>>::Value`) once `M` is given its type.
  static BOUNDS: std::cell::RefCell<Vec<(syn::Ident, syn::Path)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The bounds of `generics`' type parameters, for `substitute` while `f` runs.
fn with_bounds<R>(generics: &syn::Generics, f: impl FnOnce() -> R) -> R {
  let mut bounds = Vec::new();
  for param in &generics.params {
    let syn::GenericParam::Type(param) = param else {
      continue;
    };
    let first = param.bounds.iter().find_map(|bound| match bound {
      TypeParamBound::Trait(bound) => Some(bound.path.clone()),
      _ => None,
    });
    if let Some(path) = first {
      bounds.push((param.ident.clone(), path));
    }
  }
  let before = BOUNDS.with(|held| std::mem::replace(&mut *held.borrow_mut(), bounds));
  let made = f();
  BOUNDS.with(|held| *held.borrow_mut() = before);
  made
}

fn substitute_in(ty: &mut Type, map: &[(syn::Ident, Type)]) {
  match ty {
    Type::Path(path) => {
      if let Some(qself) = &mut path.qself {
        substitute_in(&mut qself.ty, map);
      }
      // `M::Value`, `M` given a type: `<Given as Bound>::Value`.
      if path.qself.is_none() && path.path.segments.len() >= 2 && path.path.segments[0].arguments.is_none() {
        let first = path.path.segments[0].ident.clone();
        let bound = BOUNDS.with(|held| {
          held
            .borrow()
            .iter()
            .find(|(ident, _)| *ident == first)
            .map(|(_, bound)| bound.clone())
        });
        if let (Some(bound), Some((_, with))) = (bound, map.iter().find(|(ident, _)| *ident == first)) {
          let mut bound_ty = Type::Path(syn::TypePath {
            qself: None,
            path: bound,
          });
          substitute_in(&mut bound_ty, map);
          let rest: Vec<&syn::PathSegment> = path.path.segments.iter().skip(1).collect();
          *ty = syn::parse_quote!(<#with as #bound_ty>::#(#rest)::*);
          return;
        }
      }
      if path.qself.is_none() && path.path.segments.len() == 1 {
        if let Some((_, with)) = map.iter().find(|(ident, _)| path.path.is_ident(ident)) {
          *ty = with.clone();
          return;
        }
      }
      for segment in &mut path.path.segments {
        if let PathArguments::AngleBracketed(arguments) = &mut segment.arguments {
          for argument in &mut arguments.args {
            match argument {
              GenericArgument::Type(inner) => substitute_in(inner, map),
              GenericArgument::AssocType(item) => substitute_in(&mut item.ty, map),
              _ => {}
            }
          }
        }
      }
    }
    Type::ImplTrait(bounds) => {
      for bound in &mut bounds.bounds {
        if let TypeParamBound::Trait(bound) = bound {
          for segment in &mut bound.path.segments {
            match &mut segment.arguments {
              PathArguments::AngleBracketed(arguments) => {
                for argument in &mut arguments.args {
                  match argument {
                    GenericArgument::Type(inner) => substitute_in(inner, map),
                    GenericArgument::AssocType(item) => substitute_in(&mut item.ty, map),
                    _ => {}
                  }
                }
              }
              PathArguments::Parenthesized(arguments) => {
                for input in &mut arguments.inputs {
                  substitute_in(input, map);
                }
                if let ReturnType::Type(_, output) = &mut arguments.output {
                  substitute_in(output, map);
                }
              }
              PathArguments::None => {}
            }
          }
        }
      }
    }
    Type::Reference(reference) => substitute_in(&mut reference.elem, map),
    Type::Slice(slice) => substitute_in(&mut slice.elem, map),
    Type::Tuple(tuple) => {
      for elem in &mut tuple.elems {
        substitute_in(elem, map);
      }
    }
    _ => {}
  }
}

fn setter_of(function: &ImplItemFn, concrete: &[(syn::Ident, Type)]) -> Option<Setter> {
  if !matches!(function.vis, syn::Visibility::Public(_)) {
    return None;
  }
  let mut generics = generics_of(&function.sig.generics, concrete)?;
  // The impl's own type parameters, as the attribute names them.
  generics.extend(concrete.iter().cloned());
  if !matches!(function.sig.inputs.first(), Some(FnArg::Receiver(receiver)) if receiver.reference.is_none()) {
    return None;
  }
  if !is_self(&function.sig.output) {
    return None;
  }
  let name = function.sig.ident.to_string();
  if NOT_PROPS.contains(&name.as_str()) {
    return None;
  }
  let params = function
    .sig
    .inputs
    .iter()
    .skip(1)
    .map(|input| match input {
      FnArg::Typed(typed) => param_of(&substitute(&typed.ty, &generics)),
      FnArg::Receiver(_) => None,
    })
    .collect::<Option<Vec<_>>>()?;
  Some(Setter {
    method: function.sig.ident.clone(),
    name,
    doc: doc_of(&function.attrs),
    params,
    cfgs: function
      .attrs
      .iter()
      .filter(|attribute| attribute.path().is_ident("cfg"))
      .cloned()
      .collect(),
  })
}

/// What the attribute makes of a builder: an element built by name and the type from a map (a component), or the
/// type from a map alone (a builder of a value, such as a part's style).
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
  Component,
  Builder,
  /// The setters of a block that is not the constructor's (`impl<T, V> Listbox<T, V>`), for the constructor's block
  /// (`#[dynamic_component(setters)]`) to take.
  Setters,
}

/// Takes `#[dynamic(..)]` off every function of the block: what a block that several attributes read is emitted as.
pub fn strip_dynamic(item: &mut ItemImpl) -> syn::Result<()> {
  for impl_item in &mut item.items {
    if let ImplItem::Fn(function) = impl_item {
      skip_of(&mut function.attrs)?;
    }
  }
  Ok(())
}

/// `#[dynamic(skip = "why")]`: taken off the function, with its reason.
fn skip_of(attributes: &mut Vec<Attribute>) -> syn::Result<Option<String>> {
  let mut reason = None;
  let mut kept = Vec::new();
  for attribute in attributes.drain(..) {
    if !attribute.path().is_ident("dynamic") {
      kept.push(attribute);
      continue;
    }
    attribute.parse_nested_meta(|meta| {
      if meta.path.is_ident("skip") {
        let why: syn::LitStr = meta.value()?.parse()?;
        reason = Some(why.value());
        Ok(())
      } else {
        Err(meta.error("#[dynamic] on a component's setter takes skip = \"why\""))
      }
    })?;
  }
  *attributes = kept;
  Ok(reason)
}

/// What the attribute is told: the element's name, its constructor, and types for type parameters.
#[derive(Default)]
pub struct Options {
  pub name: Option<String>,
  /// The component is not built by name, and why: its `new` takes a handle of Rust's.
  pub skip: Option<String>,
  pub constructor: Option<syn::Ident>,
  pub concrete: Vec<(syn::Ident, Type)>,
  /// A builder's value is also given as its text and told as it.
  pub text: bool,
  /// The component also takes the setters of its type's other block (`#[dynamic_setters]`).
  pub setters: bool,
}

pub fn expand(options: Options, item: ItemImpl, kind: Kind) -> syn::Result<TokenStream> {
  let generics = item.generics.clone();
  with_bounds(&generics, || expand_inner(options, item, kind))
}

fn expand_inner(options: Options, mut item: ItemImpl, kind: Kind) -> syn::Result<TokenStream> {
  let Options {
    name,
    skip,
    constructor: constructor_name,
    concrete,
    text,
    setters: with_setters,
  } = options;
  let concrete_self = substitute(&item.self_ty, &concrete);
  if let Some(why) = skip {
    let self_ty = &concrete_self;
    return Ok(quote! {
      #item
      #[cfg(feature = "dynamic")]
      impl #self_ty {
        #[doc(hidden)]
        pub(crate) fn dynamic_intrinsic() -> ::std::option::Option<crate::dynamic::Intrinsic> {
          ::std::option::Option::None
        }

        #[doc(hidden)]
        pub(crate) fn dynamic_left_out() -> ::std::vec::Vec<&'static str> {
          ::std::vec::Vec::new()
        }

        #[doc(hidden)]
        pub(crate) fn dynamic_skipped() -> ::std::vec::Vec<(&'static str, &'static str)> {
          ::std::vec![("new", #why)]
        }
      }
    });
  }
  // What a binding is not to give, with why: a handle of Rust's, a closure over Rust's state.
  let mut skipped: Vec<(String, String)> = Vec::new();
  for impl_item in &mut item.items {
    if let ImplItem::Fn(function) = impl_item {
      if let Some(why) = skip_of(&mut function.attrs)? {
        skipped.push((function.sig.ident.to_string(), why));
      }
    }
  }
  if item.trait_.is_some() {
    return Err(syn::Error::new(
      item.span(),
      "#[dynamic_component] is for a component's own impl",
    ));
  }
  for param in &item.generics.params {
    let syn::GenericParam::Type(param) = param else {
      continue;
    };
    if !concrete.iter().any(|(ident, _)| *ident == param.ident) {
      return Err(syn::Error::new(
        param.span(),
        format!("the impl's {0} is given a type for bindings: {0} = Type", param.ident),
      ));
    }
  }
  let self_ty = &concrete_self;
  let type_name = match &item.self_ty.as_ref() {
    Type::Path(path) => path.path.segments.last().map(|segment| segment.ident.to_string()),
    _ => None,
  }
  .ok_or_else(|| syn::Error::new(self_ty.span(), "a component's type is named"))?;
  let name = name.unwrap_or(type_name);

  let mut constructor = None;
  let mut setters = Vec::new();
  let mut unread: Vec<String> = Vec::new();
  for impl_item in &item.items {
    let ImplItem::Fn(function) = impl_item else { continue };
    if skipped.iter().any(|(skip, _)| function.sig.ident == skip) {
      continue;
    }
    let is_constructor = match &constructor_name {
      Some(constructor) => function.sig.ident == *constructor,
      None => function.sig.ident == "new",
    };
    // A constructor of some builds alone (`#[cfg]`) is not one the element is built by.
    let configured = function.attrs.iter().any(|attribute| attribute.path().is_ident("cfg"));
    if is_constructor
      && !configured
      && matches!(function.vis, syn::Visibility::Public(_))
      && generics_of(&function.sig.generics, &concrete).is_some()
      && !matches!(function.sig.inputs.first(), Some(FnArg::Receiver(_)))
    {
      constructor = Some(function);
    } else if let Some(setter) = setter_of(function, &concrete) {
      setters.push(setter);
    } else if is_setter_shaped(function) {
      unread.push(function.sig.ident.to_string());
    }
  }
  if constructor.is_none() && kind != Kind::Setters {
    return Ok(quote! {
      #item
      #[cfg(feature = "dynamic")]
      impl #self_ty {
        /// Not built by name: it has no `new`.
        #[doc(hidden)]
        pub(crate) fn dynamic_intrinsic() -> ::std::option::Option<crate::dynamic::Intrinsic> {
          ::std::option::Option::None
        }

        #[doc(hidden)]
        pub(crate) fn dynamic_left_out() -> ::std::vec::Vec<&'static str> {
          ::std::vec!["new"]
        }

        #[doc(hidden)]
        pub(crate) fn dynamic_skipped() -> ::std::vec::Vec<(&'static str, &'static str)> {
          ::std::vec::Vec::new()
        }
      }
    });
  }

  // `new`'s parameters, by name.
  let mut needed = Vec::new();
  let mut constructor_generics = constructor
    .and_then(|constructor| generics_of(&constructor.sig.generics, &concrete))
    .unwrap_or_default();
  constructor_generics.extend(concrete.iter().cloned());
  let constructor_ident = constructor.map(|constructor| constructor.sig.ident.clone());
  for input in constructor.iter().flat_map(|constructor| constructor.sig.inputs.iter()) {
    let FnArg::Typed(typed) = input else { continue };
    let Pat::Ident(pattern) = &*typed.pat else {
      return Err(syn::Error::new(typed.pat.span(), "a parameter of new is named"));
    };
    let Some(param) = param_of(&substitute(&typed.ty, &constructor_generics)) else {
      return Ok(quote! {
        #item
        #[cfg(feature = "dynamic")]
        impl #self_ty {
          /// Not built by name: its `new` takes what no binding gives.
          #[doc(hidden)]
          pub(crate) fn dynamic_intrinsic() -> ::std::option::Option<crate::dynamic::Intrinsic> {
            ::std::option::Option::None
          }

          #[doc(hidden)]
          pub(crate) fn dynamic_left_out() -> ::std::vec::Vec<&'static str> {
            ::std::vec!["new"]
          }

          #[doc(hidden)]
          pub(crate) fn dynamic_skipped() -> ::std::vec::Vec<(&'static str, &'static str)> {
            ::std::vec::Vec::new()
          }
        }
      });
    };
    needed.push((pattern.ident.to_string(), param));
  }

  let children_setter = setters
    .iter()
    .find(|setter| {
      (setter.name == "children" || setter.name == "child")
        && matches!(setter.params.as_slice(), [Param::Value { ty, .. }] if quote!(#ty).to_string().contains("Element"))
    })
    .filter(|_| kind != Kind::Builder);
  let text_param = needed
    .iter()
    .map(|(name, _)| name.clone())
    .find(|name| TEXT_PARAMS.contains(&name.as_str()));
  let text_param = text_param.filter(|_| kind == Kind::Component);
  let children = match (children_setter, &text_param) {
    (Some(_), _) => quote!(crate::dynamic::Children::Elements),
    (None, Some(_)) => quote!(crate::dynamic::Children::Text),
    // The other block's children setter, if it has one.
    (None, None) if with_setters => quote! {
      if Self::dynamic_setters_take_children() {
        crate::dynamic::Children::Elements
      } else {
        crate::dynamic::Children::None
      }
    },
    (None, None) => quote!(crate::dynamic::Children::None),
  };

  let mut entries = Vec::new();
  let mut needed_tys = Vec::new();
  let mut reads = Vec::new();
  let mut passes = Vec::new();
  for (index, (prop, param)) in needed.iter().enumerate() {
    let arg = format_ident!("needed_arg{index}");
    let value = format_ident!("needed{index}");
    let (ty, read, pass) = read(param, &arg, &value, prop);
    let doc = format!("What `{name}` needs: its `{prop}`.");
    needed_tys.push(ty.clone());
    entries.push(quote! {
      if let ::std::option::Option::Some(ty) = #ty {
        table.push(crate::dynamic::Property { name: #prop, ty, doc: #doc });
      }
    });
    let fallback = if text_param.as_deref() == Some(prop.as_str()) {
      quote!(.or_else(|| props.take("text")))
    } else {
      quote!()
    };
    reads.push(quote! {
      let #arg = props.take(#prop) #fallback .ok_or_else(|| crate::dynamic::DynError::Value {
        modifier: #prop.to_owned(),
        expected: ::std::format!("a value ({} needs it)", #name),
        got: "nothing".to_owned(),
      })?;
      #read
    });
    passes.push(pass);
  }

  let skipped_names: Vec<&String> = skipped.iter().map(|(name, _)| name).collect();
  let skipped_whys: Vec<&String> = skipped.iter().map(|(_, why)| why).collect();
  let mut applies = Vec::new();
  let mut lenient_applies: Vec<TokenStream> = Vec::new();
  let mut left_out = Vec::new();
  for setter in &setters {
    // A setter of a name `new` takes is that prop: `new` gives it.
    if children_setter.is_some_and(|children| children.name == setter.name)
      || needed.iter().any(|(prop, _)| *prop == setter.name)
    {
      continue;
    }
    let method = &setter.method;
    let prop = &setter.name;
    let doc = if setter.doc.is_empty() {
      format!("Its `{prop}`.")
    } else {
      setter.doc.clone()
    };
    let cfgs = &setter.cfgs;
    let mut tys = Vec::new();
    let mut body = Vec::new();
    let mut setter_passes = Vec::new();
    let single = setter.params.len() == 1;
    for (index, param) in setter.params.iter().enumerate() {
      let arg = format_ident!("part{index}");
      let value = format_ident!("value{index}");
      let (ty, read, pass) = read(param, &arg, &value, prop);
      tys.push(ty);
      if single {
        body.push(quote!(let #arg = arg; #read));
      } else {
        body.push(quote! {
          let #arg = parts.next().expect("parts gives as many as asked");
          #read
        });
      }
      setter_passes.push(pass);
    }
    let count = setter.params.len();
    let ty = match count {
      0 => quote!(::std::option::Option::Some(crate::dynamic::DynType::Bool)),
      1 => quote!(#(#tys)*),
      _ => quote! {{
        let tys: ::std::vec::Vec<::std::option::Option<crate::dynamic::DynType>> = ::std::vec![#(#tys),*];
        if tys.iter().all(::std::option::Option::is_some) {
          let tys: ::std::vec::Vec<crate::dynamic::DynType> = tys.into_iter().flatten().collect();
          ::std::option::Option::Some(crate::dynamic::DynType::Args(::std::boxed::Box::leak(tys.into_boxed_slice())))
        } else {
          ::std::option::Option::None
        }
      }},
    };
    let values: Vec<syn::Ident> = (0..count).map(|index| format_ident!("value{index}")).collect();
    let lenient = match count {
      0 => quote! {
        match arg.bool() {
          ::std::result::Result::Ok(true) => component = component.#method(),
          ::std::result::Result::Ok(false) => {}
          ::std::result::Result::Err(why) => crate::dynamic::told_wrong(&why),
        }
      },
      _ => {
        let parts = if count > 1 {
          quote!(let mut parts = arg.parts(#count)?.into_iter();)
        } else {
          quote!()
        };
        quote! {
          let read = (move || -> ::std::result::Result<_, crate::dynamic::DynError> {
            #parts
            #(#body)*
            ::std::result::Result::Ok((#(#values,)*))
          })();
          match read {
            ::std::result::Result::Ok((#(#values,)*)) => component = component.#method(#(#setter_passes),*),
            ::std::result::Result::Err(why) => crate::dynamic::told_wrong(&why),
          }
        }
      }
    };
    lenient_applies.push(quote! {
      #(#cfgs)*
      if (#ty).is_some() {
        if let ::std::option::Option::Some(arg) = props.take(#prop) {
          #lenient
        }
      }
    });
    let apply = match count {
      0 => quote! {
        if arg.bool()? {
          component = component.#method();
        }
      },
      1 => quote! {
        #(#body)*
        component = component.#method(#(#setter_passes),*);
      },
      _ => quote! {
        let mut parts = arg.parts(#count)?.into_iter();
        #(#body)*
        component = component.#method(#(#setter_passes),*);
      },
    };
    entries.push(quote! {
      #(#cfgs)*
      if let ::std::option::Option::Some(ty) = #ty {
        table.push(crate::dynamic::Property { name: #prop, ty, doc: #doc });
      }
    });
    left_out.push(quote! {
      #(#cfgs)*
      if (#ty).is_none() {
        left.push(#prop);
      }
    });
    applies.push(quote! {
      #(#cfgs)*
      if (#ty).is_some() {
        if let ::std::option::Option::Some(arg) = props.take(#prop) {
          #apply
        }
      }
    });
  }

  let children_apply = match children_setter {
    Some(setter) if setter.name == "children" => quote! {
      if !children.is_empty() {
        component = component.children(children);
      }
    },
    Some(_) => quote! {
      for child in children {
        component = component.child(child);
      }
    },
    None if with_setters => quote! {
      component = Self::dynamic_apply_setter_children(component, children);
    },
    None => quote!(let _ = children;),
  };
  let takes_children = children_setter.is_some();
  let doc = format!("lurq::ui's {name}, built from its own setters.");
  let expected = format!("a map of {name}'s props");
  // What a binding's types call the value: the element's name (`ListboxMultiple` is not `Listbox`'s).
  let type_label = name.clone();
  let needed_names: Vec<&String> = needed.iter().map(|(prop, _)| prop).collect();
  if kind == Kind::Setters {
    let skipped_names: Vec<&String> = skipped.iter().map(|(name, _)| name).collect();
    let skipped_whys: Vec<&String> = skipped.iter().map(|(_, why)| why).collect();
    return Ok(quote! {
      #[cfg(feature = "dynamic")]
      #[allow(clippy::all, unused_imports, unused_mut, unused_variables, unreachable_code)]
      impl #self_ty {
        /// The setters of this block a binding is not to give, each with why.
        #[doc(hidden)]
        pub(crate) fn dynamic_setters_skipped() -> ::std::vec::Vec<(&'static str, &'static str)> {
          ::std::vec![#((#skipped_names, #skipped_whys)),*]
        }

        /// The setters of this block a binding cannot give yet.
        #[doc(hidden)]
        pub(crate) fn dynamic_setters_left_out() -> ::std::vec::Vec<&'static str> {
          use crate::dynamic::probe::{Reads as _, ReadsNot as _, Tells as _, TellsNot as _, Answers as _, AnswersOrNothing as _, AnswersNot as _, Applies as _, AppliesNot as _};
          let mut left: ::std::vec::Vec<&'static str> = ::std::vec![#(#unread),*];
          #(#left_out)*
          left
        }

        #[doc(hidden)]
        pub(crate) fn dynamic_setter_props() -> &'static [crate::dynamic::Property] {
          use crate::dynamic::probe::{Reads as _, ReadsNot as _, Tells as _, TellsNot as _, Answers as _, AnswersOrNothing as _, AnswersNot as _, Applies as _, AppliesNot as _};
          static TABLE: ::std::sync::OnceLock<::std::vec::Vec<crate::dynamic::Property>> = ::std::sync::OnceLock::new();
          TABLE.get_or_init(|| {
            let mut table = ::std::vec::Vec::new();
            #(#entries)*
            table
          })
        }

        /// Each setter of this block a binding gave.
        #[doc(hidden)]
        pub(crate) fn dynamic_apply_setters(
          mut component: Self,
          props: &mut crate::dynamic::DynProps,
        ) -> ::std::result::Result<Self, crate::dynamic::DynError> {
          use crate::dynamic::probe::{Reads as _, ReadsNot as _, Tells as _, TellsNot as _, Answers as _, AnswersOrNothing as _, AnswersNot as _, Applies as _, AppliesNot as _};
          #(#applies)*
          Ok(component)
        }

        /// Each setter of this block a binding gave, a value that does not fit told and left out.
        #[doc(hidden)]
        pub(crate) fn dynamic_apply_setters_leniently(
          mut component: Self,
          props: &mut crate::dynamic::DynProps,
        ) -> Self {
          use crate::dynamic::probe::{Reads as _, ReadsNot as _, Tells as _, TellsNot as _, Answers as _, AnswersOrNothing as _, AnswersNot as _, Applies as _, AppliesNot as _};
          #(#lenient_applies)*
          component
        }

        #[doc(hidden)]
        pub(crate) fn dynamic_setters_take_children() -> bool {
          #takes_children
        }

        #[doc(hidden)]
        pub(crate) fn dynamic_apply_setter_children(
          mut component: Self,
          children: ::std::vec::Vec<crate::node::Element>,
        ) -> Self {
          #children_apply
          component
        }
      }
    });
  }
  let constructor_ident = constructor_ident.expect("a component's or a builder's block has its constructor");
  let (setters_skipped, setters_left_out, setters_props, setters_apply) = if with_setters {
    (
      quote!(skipped.extend(Self::dynamic_setters_skipped());),
      quote! {
        left.extend(
          Self::dynamic_setters_left_out()
            .into_iter()
            .filter(|setter| ![#(#needed_names),*].contains(setter)),
        );
      },
      quote! {
        for property in Self::dynamic_setter_props() {
          if ![#(#needed_names),*].contains(&property.name) && !table.iter().any(|own: &crate::dynamic::Property| own.name == property.name) {
            table.push(property.clone());
          }
        }
      },
      quote!(component = Self::dynamic_apply_setters(component, props)?;),
    )
  } else {
    (quote!(), quote!(), quote!(), quote!())
  };
  let setters_lenient = if with_setters {
    quote!(component = Self::dynamic_apply_setters_leniently(component, props);)
  } else {
    quote!()
  };
  // A value whose `new` takes one text: the text alone stands for it (`"Home"` for `{ label: "Home" }`).
  let shorthand = match needed.as_slice() {
    [(prop, Param::Str)] => quote!(::std::option::Option::Some(#prop)),
    [(prop, Param::Value { ty, .. })]
      if ["Arc < str >", "String", "Name", "RoleName"]
        .iter()
        .any(|text| quote!(#ty).to_string().ends_with(text)) =>
    {
      quote!(::std::option::Option::Some(#prop))
    }
    _ => quote!(::std::option::Option::None),
  };
  let (text_read, text_part) = if text {
    let expected_text = format!("{name}'s text, or a map of its props");
    (
      quote! {
        if let crate::dynamic::DynValue::String(given) = arg.value() {
          let error = arg.error(#expected_text);
          return given.parse::<Self>().map_err(|_| error);
        }
      },
      quote! {
        /// Told as its text, which it is also given as.
        #[cfg(feature = "dynamic")]
        impl crate::dynamic::ToDyn for #self_ty {
          const TY: crate::dynamic::DynType = crate::dynamic::DynType::String;

          fn to_dyn(&self) -> crate::dynamic::DynValue {
            crate::dynamic::DynValue::string(self.to_string())
          }
        }
      },
    )
  } else {
    (quote!(), quote!())
  };
  let component_part = if kind == Kind::Component {
    quote! {
      #[cfg(feature = "dynamic")]
      #[allow(clippy::all, unused_imports, unused_mut, unused_variables, unreachable_code)]
      impl #self_ty {
        /// The component as an element a binding builds by name: generated by `#[lurq_macros::dynamic_component]`.
        /// `None` where its `new` takes what lurq cannot read from a binding.
        #[doc(hidden)]
        pub(crate) fn dynamic_intrinsic() -> ::std::option::Option<crate::dynamic::Intrinsic> {
          use crate::dynamic::probe::{Reads as _, ReadsNot as _, Tells as _, TellsNot as _, Answers as _, AnswersOrNothing as _, AnswersNot as _, Applies as _, AppliesNot as _};
          let needed: ::std::vec::Vec<::std::option::Option<crate::dynamic::DynType>> = ::std::vec![#(#needed_tys),*];
          if !needed.iter().all(::std::option::Option::is_some) {
            return ::std::option::Option::None;
          }
          ::std::option::Option::Some(crate::dynamic::Intrinsic::generated(
            #name,
            #doc,
            #children,
            Self::dynamic_props(),
            Self::dynamic_build,
          ))
        }

        fn dynamic_build(
          props: &mut crate::dynamic::DynProps,
          children: ::std::vec::Vec<crate::node::Element>,
        ) -> ::std::result::Result<crate::node::Element, crate::dynamic::DynError> {
          let mut component = Self::dynamic_make(props)?;
          #children_apply
          Ok(component.into())
        }
      }
    }
  } else {
    quote!()
  };

  Ok(quote! {
    #item

    #[cfg(feature = "dynamic")]
    #[allow(clippy::all, unused_imports, unused_mut, unused_variables, unreachable_code)]
    impl #self_ty {
      /// The setters a binding is not to give, each with why.
      #[doc(hidden)]
      pub(crate) fn dynamic_skipped() -> ::std::vec::Vec<(&'static str, &'static str)> {
        let mut skipped: ::std::vec::Vec<(&'static str, &'static str)> = ::std::vec![#((#skipped_names, #skipped_whys)),*];
        #setters_skipped
        skipped
      }

      /// The setters a binding cannot give yet: their types have no conversion.
      #[doc(hidden)]
      pub(crate) fn dynamic_left_out() -> ::std::vec::Vec<&'static str> {
        use crate::dynamic::probe::{Reads as _, ReadsNot as _, Tells as _, TellsNot as _, Answers as _, AnswersOrNothing as _, AnswersNot as _, Applies as _, AppliesNot as _};
        let mut left: ::std::vec::Vec<&'static str> = ::std::vec![#(#unread),*];
        #(#left_out)*
        #setters_left_out
        left
      }

      pub(crate) fn dynamic_props() -> &'static [crate::dynamic::Property] {
        use crate::dynamic::probe::{Reads as _, ReadsNot as _, Tells as _, TellsNot as _, Answers as _, AnswersOrNothing as _, AnswersNot as _, Applies as _, AppliesNot as _};
        static TABLE: ::std::sync::OnceLock<::std::vec::Vec<crate::dynamic::Property>> = ::std::sync::OnceLock::new();
        TABLE.get_or_init(|| {
          let mut table = ::std::vec::Vec::new();
          #(#entries)*
          #setters_props
          table
        })
      }

      /// The value made from a binding's props: `new` from its parameters, then each setter given.
      pub(crate) fn dynamic_make(
        props: &mut crate::dynamic::DynProps,
      ) -> ::std::result::Result<Self, crate::dynamic::DynError> {
        use crate::dynamic::probe::{Reads as _, ReadsNot as _, Tells as _, TellsNot as _, Answers as _, AnswersOrNothing as _, AnswersNot as _, Applies as _, AppliesNot as _};
        #(#reads)*
        let mut component = Self::#constructor_ident(#(#passes),*);
        #(#applies)*
        #setters_apply
        Ok(component)
      }
    }

    #[cfg(feature = "dynamic")]
    #[allow(clippy::all, unused_imports, unused_mut, unused_variables, unreachable_code)]
    impl crate::dynamic::DynApply for #self_ty {
      const NAME: &'static str = #type_label;

      fn dynamic_props() -> &'static [crate::dynamic::Property] {
        Self::dynamic_props()
      }

      /// Each setter a binding gave, a value that does not fit told and left out.
      fn dynamic_apply(mut component: Self, props: &mut crate::dynamic::DynProps) -> Self {
        use crate::dynamic::probe::{Reads as _, ReadsNot as _, Tells as _, TellsNot as _, Answers as _, AnswersOrNothing as _, AnswersNot as _, Applies as _, AppliesNot as _};
        #(#lenient_applies)*
        #setters_lenient
        component
      }
    }

    #[cfg(feature = "dynamic")]
    impl crate::dynamic::FromDyn for #self_ty {
      const TY: crate::dynamic::DynType = crate::dynamic::DynType::Props(crate::dynamic::PropsOf { name: #type_label, props: Self::dynamic_props });

      fn from_dyn(arg: crate::dynamic::Arg) -> ::std::result::Result<Self, crate::dynamic::DynError> {
        #text_read
        let (name, mut props) = crate::dynamic::DynProps::of(arg, #expected, #shorthand)?;
        let made = Self::dynamic_make(&mut props)?;
        props.done(&name)?;
        Ok(made)
      }
    }

    #text_part
    #component_part
  })
}
