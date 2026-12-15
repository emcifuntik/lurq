use proc_macro::TokenStream;
use quote::{format_ident, quote};
use syn::{
  parse_macro_input, parse_quote, AngleBracketedGenericArguments, Data, DeriveInput, Fields, GenericArgument,
  PathArguments, Type,
};

mod component;
mod dynamic;
mod mutation;
mod query;

/// Defines a typed, cached query for lurq's optional `query` feature.
#[proc_macro_attribute]
pub fn query(args: TokenStream, input: TokenStream) -> TokenStream {
  query::expand(args.into(), input.into())
    .unwrap_or_else(syn::Error::into_compile_error)
    .into()
}

/// Defines a typed write for lurq's optional `query` feature: what `ctx.mutation` runs, with its pending state,
/// its error, and the queries a success invalidates (`invalidates = [get_task::all()]`).
#[proc_macro_attribute]
pub fn mutation(args: TokenStream, input: TokenStream) -> TokenStream {
  mutation::expand(args.into(), input.into())
    .unwrap_or_else(syn::Error::into_compile_error)
    .into()
}

/// The modifiers of lurq's `NodeUpdate` a binding sets by name (`lurq::dynamic`), generated from the trait: see
/// `dynamic.rs`. For lurq itself.
#[doc(hidden)]
#[proc_macro_attribute]
pub fn dynamic_table(args: TokenStream, input: TokenStream) -> TokenStream {
  if !args.is_empty() {
    return syn::Error::new(proc_macro2::Span::call_site(), "#[dynamic_table] takes nothing")
      .into_compile_error()
      .into();
  }
  let item = parse_macro_input!(input as syn::ItemTrait);
  dynamic::expand(item)
    .unwrap_or_else(syn::Error::into_compile_error)
    .into()
}

/// A `lurq::ui` component as an element a binding builds by name (`lurq::dynamic`), generated from its `new` and its
/// setters: see `component.rs`. For lurq itself.
#[doc(hidden)]
#[proc_macro_attribute]
pub fn dynamic_component(args: TokenStream, input: TokenStream) -> TokenStream {
  // `name = "X"`, `new = constructor`, and `T = f32` for a type parameter the generator cannot tell.
  let mut options = component::Options::default();
  let parser = syn::meta::parser(|meta| {
    if meta.path.is_ident("name") {
      options.name = Some(meta.value()?.parse::<syn::LitStr>()?.value());
    } else if meta.path.is_ident("skip") {
      options.skip = Some(meta.value()?.parse::<syn::LitStr>()?.value());
    } else if meta.path.is_ident("new") {
      options.constructor = Some(meta.value()?.parse::<syn::Ident>()?);
    } else if meta.path.is_ident("setters") {
      options.setters = true;
    } else if let Some(ident) = meta.path.get_ident() {
      options
        .concrete
        .push((ident.clone(), meta.value()?.parse::<syn::Type>()?));
    } else {
      return Err(meta.error("#[dynamic_component] takes name = \"X\", new = f, or T = Type"));
    }
    Ok(())
  });
  parse_macro_input!(args with parser);
  let item = parse_macro_input!(input as syn::ItemImpl);
  component::expand(options, item, component::Kind::Component)
    .unwrap_or_else(syn::Error::into_compile_error)
    .into()
}

/// The setters of a component's block that is not its constructor's (`impl<T, V> Listbox<T, V>`), for each of the
/// types given (`T = DynKey, V = DynKey; T = DynKey, V = [DynKey]`), taken by the constructor's block with
/// `#[dynamic_component(.., setters)]`. For lurq itself.
#[doc(hidden)]
#[proc_macro_attribute]
pub fn dynamic_setters(args: TokenStream, input: TokenStream) -> TokenStream {
  use syn::parse::Parser;
  let sets = syn::punctuated::Punctuated::<Types, syn::Token![;]>::parse_terminated.parse(args);
  let sets = match sets {
    Ok(sets) => sets,
    Err(error) => return error.into_compile_error().into(),
  };
  let mut item = parse_macro_input!(input as syn::ItemImpl);
  let mut out = proc_macro2::TokenStream::new();
  // A block without type parameters is one instance of itself.
  let sets: Vec<Types> = if sets.is_empty() {
    vec![Types(Vec::new())]
  } else {
    sets.into_iter().collect()
  };
  for set in sets {
    let options = component::Options {
      concrete: set.0,
      ..component::Options::default()
    };
    match component::expand(options, item.clone(), component::Kind::Setters) {
      Ok(tokens) => out.extend(tokens),
      Err(error) => return error.into_compile_error().into(),
    }
  }
  if let Err(error) = component::strip_dynamic(&mut item) {
    return error.into_compile_error().into();
  }
  quote::quote!(#item #out).into()
}

/// `T = Type, V = Type`: the types of one instance of a generic block.
struct Types(Vec<(syn::Ident, syn::Type)>);

impl syn::parse::Parse for Types {
  fn parse(input: syn::parse::ParseStream) -> syn::Result<Self> {
    let mut types = Vec::new();
    while !input.is_empty() && !input.peek(syn::Token![;]) {
      let ident: syn::Ident = input.parse()?;
      input.parse::<syn::Token![=]>()?;
      let ty: syn::Type = input.parse()?;
      types.push((ident, ty));
      if input.peek(syn::Token![,]) {
        input.parse::<syn::Token![,]>()?;
      }
    }
    Ok(Self(types))
  }
}

/// A builder of a value (a part's style) a binding gives as a map of its setters (`lurq::dynamic::FromDyn`),
/// generated as `dynamic_component` generates a component's. For lurq itself.
#[doc(hidden)]
#[proc_macro_attribute]
pub fn dynamic_builder(args: TokenStream, input: TokenStream) -> TokenStream {
  // `text`: the value is also given as its text (`FromStr`), and told as it (`Display`); `T = Type` as for a component.
  let mut options = component::Options::default();
  let parser = syn::meta::parser(|meta| {
    if meta.path.is_ident("text") {
      options.text = true;
    } else if meta.path.is_ident("setters") {
      options.setters = true;
    } else if meta.path.is_ident("new") {
      options.constructor = Some(meta.value()?.parse::<syn::Ident>()?);
    } else if let Some(ident) = meta.path.get_ident() {
      options
        .concrete
        .push((ident.clone(), meta.value()?.parse::<syn::Type>()?));
    } else {
      return Err(meta.error("#[dynamic_builder] takes text, setters, new = f, or T = Type"));
    }
    Ok(())
  });
  parse_macro_input!(args with parser);
  let item = parse_macro_input!(input as syn::ItemImpl);
  component::expand(options, item, component::Kind::Builder)
    .unwrap_or_else(syn::Error::into_compile_error)
    .into()
}

/// `lurq::dynamic::FromDyn` and `ToDyn` for a struct of named fields: a binding gives it as a map of its fields by
/// their names, and is told it as one. `#[dyn_struct(default)]`: a field left out is the struct's default's;
/// `#[dyn_struct(to)]`: told only (a struct that borrows). For lurq itself; under its feature `dynamic`.
#[doc(hidden)]
#[proc_macro_derive(DynStruct, attributes(dyn_struct))]
pub fn derive_dyn_struct(input: TokenStream) -> TokenStream {
  let input = parse_macro_input!(input as DeriveInput);
  let (mut default, mut to_only) = (false, false);
  for attribute in &input.attrs {
    if !attribute.path().is_ident("dyn_struct") {
      continue;
    }
    let parsed = attribute.parse_nested_meta(|meta| {
      if meta.path.is_ident("default") {
        default = true;
      } else if meta.path.is_ident("to") {
        to_only = true;
      } else {
        return Err(meta.error("#[dyn_struct] takes default or to"));
      }
      Ok(())
    });
    if let Err(error) = parsed {
      return error.into_compile_error().into();
    }
  }
  let name = &input.ident;
  let Data::Struct(data) = &input.data else {
    return syn::Error::new(proc_macro2::Span::call_site(), "DynStruct is for a struct")
      .into_compile_error()
      .into();
  };
  let Fields::Named(fields) = &data.fields else {
    return syn::Error::new(
      proc_macro2::Span::call_site(),
      "DynStruct is for a struct of named fields",
    )
    .into_compile_error()
    .into();
  };
  let idents: Vec<&syn::Ident> = fields.named.iter().filter_map(|field| field.ident.as_ref()).collect();
  let keys: Vec<String> = idents.iter().map(|ident| ident.to_string()).collect();
  let tys: Vec<&syn::Type> = fields.named.iter().map(|field| &field.ty).collect();
  let type_params: Vec<&syn::Ident> = input.generics.type_params().map(|param| &param.ident).collect();
  let (_, ty_generics, _) = input.generics.split_for_impl();
  let params = &input.generics.params;
  let to_bounds = type_params
    .iter()
    .map(|param| quote::quote!(#param: crate::dynamic::ToDyn));
  let to_impl = quote::quote! {
    #[cfg(feature = "dynamic")]
    impl<#params> crate::dynamic::ToDyn for #name #ty_generics where #(#to_bounds),* {
      const TY: crate::dynamic::DynType =
        crate::dynamic::DynType::Struct(&[#((#keys, <#tys as crate::dynamic::ToDyn>::TY)),*]);

      fn to_dyn(&self) -> crate::dynamic::DynValue {
        crate::dynamic::DynValue::map([#((#keys, crate::dynamic::ToDyn::to_dyn(&self.#idents))),*])
      }
    }
  };
  if to_only {
    return to_impl.into();
  }
  let expected = format!("a map of {name}'s fields");
  let from_bounds = type_params
    .iter()
    .map(|param| quote::quote!(#param: crate::dynamic::FromDyn));
  let build = if default {
    quote::quote! {
      let mut made: Self = ::std::default::Default::default();
      #(
        if let ::std::option::Option::Some(value) = fields.take::<#tys>(#keys)? {
          made.#idents = value;
        }
      )*
    }
  } else {
    // A field of an `Option` left out is none.
    let reads = idents.iter().zip(&keys).zip(&tys).map(|((ident, key), ty)| {
      let optional =
        matches!(ty, syn::Type::Path(path) if path.path.segments.last().is_some_and(|last| last.ident == "Option"));
      if optional {
        quote::quote!(#ident: fields.take::<#ty>(#key)?.flatten(),)
      } else {
        quote::quote! {
          #ident: fields.take::<#ty>(#key)?.ok_or_else(|| crate::dynamic::DynError::Value {
            modifier: #key.to_owned(),
            expected: ::std::format!("a value ({} needs it)", ::std::stringify!(#name)),
            got: "nothing".to_owned(),
          })?,
        }
      }
    });
    quote::quote! {
      let made = Self { #(#reads)* };
    }
  };
  quote::quote! {
    #to_impl

    #[cfg(feature = "dynamic")]
    impl<#params> crate::dynamic::FromDyn for #name #ty_generics where #(#from_bounds),* {
      const TY: crate::dynamic::DynType =
        crate::dynamic::DynType::Struct(&[#((#keys, <#tys as crate::dynamic::FromDyn>::TY)),*]);

      fn from_dyn(arg: crate::dynamic::Arg) -> ::std::result::Result<Self, crate::dynamic::DynError> {
        let mut fields = crate::dynamic::Fields::of(arg, #expected)?;
        #build
        fields.done()?;
        ::std::result::Result::Ok(made)
      }
    }
  }
  .into()
}

/// `lurq::dynamic::FromDyn` for an enum: a binding gives a variant without fields by its name in snake case
/// (`InAHurry` is `in_a_hurry`). For lurq itself; under its feature `dynamic`.
#[doc(hidden)]
#[proc_macro_derive(DynEnum)]
pub fn derive_dyn_enum(input: TokenStream) -> TokenStream {
  let input = parse_macro_input!(input as DeriveInput);
  let name = &input.ident;
  let Data::Enum(data) = &input.data else {
    return syn::Error::new(proc_macro2::Span::call_site(), "DynEnum is for an enum")
      .into_compile_error()
      .into();
  };
  let mut names = Vec::new();
  let mut variants = Vec::new();
  let mut told = Vec::new();
  for variant in &data.variants {
    if !matches!(variant.fields, Fields::Unit) {
      continue;
    }
    let cfgs: Vec<_> = variant
      .attrs
      .iter()
      .filter(|attribute| attribute.path().is_ident("cfg"))
      .collect();
    if !cfgs.is_empty() {
      continue;
    }
    let ident = &variant.ident;
    let mut snake = String::new();
    for (index, letter) in ident.to_string().chars().enumerate() {
      if letter.is_uppercase() && index > 0 {
        snake.push('_');
      }
      snake.extend(letter.to_lowercase());
    }
    names.push(snake.clone());
    variants.push(quote!(#snake => ::std::result::Result::Ok(#name::#ident),));
    told.push(quote!(#name::#ident => crate::dynamic::DynValue::string(#snake),));
  }
  let expected = format!("one of {}", names.join(", "));
  quote! {
    #[cfg(feature = "dynamic")]
    impl crate::dynamic::FromDyn for #name {
      const TY: crate::dynamic::DynType = crate::dynamic::DynType::Enum(&[#(#names),*]);

      fn from_dyn(arg: crate::dynamic::Arg) -> ::std::result::Result<Self, crate::dynamic::DynError> {
        let error = arg.error(#expected);
        let name = arg.string().map_err(|_| error.clone())?;
        match &*name {
          #(#variants)*
          _ => ::std::result::Result::Err(error),
        }
      }
    }

    #[cfg(feature = "dynamic")]
    impl crate::dynamic::ToDyn for #name {
      const TY: crate::dynamic::DynType = crate::dynamic::DynType::Enum(&[#(#names),*]);

      #[allow(unreachable_patterns)]
      fn to_dyn(&self) -> crate::dynamic::DynValue {
        match self {
          #(#told)*
          _ => crate::dynamic::DynValue::Null,
        }
      }
    }
  }
  .into()
}

#[proc_macro_derive(Accessors)]
pub fn derive_accessors(input: TokenStream) -> TokenStream {
  let input = parse_macro_input!(input as DeriveInput);

  let struct_name = input.ident;

  let fields = match input.data {
    Data::Struct(data_struct) => match data_struct.fields {
      Fields::Named(fields) => fields.named,
      _ => {
        return quote! {
          compile_error!("Accessors can only be derived for structs with named fields.");
        }
        .into();
      }
    },
    _ => {
      return quote! {
        compile_error!("Accessors can only be derived for structs.");
      }
      .into();
    }
  };

  let methods = fields.into_iter().map(|field| {
    let field_name = field.ident.expect("named field should have an ident");
    let field_ty = field.ty;

    let getter_name = field_name.clone();
    let with_name = format_ident!("with_{}", field_name);
    let set_name = format_ident!("set_{}", field_name);

    quote! {
      // A clone, so that a field that is not `Copy` (a role of the palette) has a getter too; for one that is,
      // the same value as a copy.
      #[allow(clippy::clone_on_copy)]
      pub fn #getter_name(&self) -> #field_ty
      where
        #field_ty: Clone,
      {
        ::core::clone::Clone::clone(&self.#field_name)
      }

      pub fn #with_name(mut self, value: #field_ty) -> Self {
        self.#field_name = value;
        self
      }

      pub fn #set_name(&mut self, value: #field_ty) {
        self.#field_name = value;
      }
    }
  });

  quote! {
    impl #struct_name {
      #(#methods)*
    }
  }
  .into()
}

#[proc_macro_derive(DevtoolsInspectable, attributes(devtools_ignore))]
pub fn derive_devtools_inspectable(input: TokenStream) -> TokenStream {
  let input = parse_macro_input!(input as DeriveInput);

  let struct_name = input.ident;
  let generics = input.generics;
  let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();
  // A type with no parameters is one type: its inspector is registered, so that DevTools reads a value of it
  // where it is given one with no bound, what a context holds. One with parameters is a type for each.
  let register = generics.params.is_empty().then(|| {
    quote! {
      ::lurq::register_inspectable!(#struct_name);
    }
  });

  let write_info = match input.data {
    Data::Struct(data_struct) => devtools_inspectable_struct_entries(data_struct.fields),
    Data::Enum(data_enum) => {
      let arms = data_enum.variants.into_iter().map(|variant| {
        let variant_name = variant.ident;
        let variant_label = variant_name.to_string();
        let pattern = match variant.fields {
          Fields::Named(_) => quote! { Self::#variant_name { .. } },
          Fields::Unnamed(_) => quote! { Self::#variant_name(..) },
          Fields::Unit => quote! { Self::#variant_name },
        };
        quote! {
          #pattern => {
            formatter.field_value(
              "variant",
              ::std::any::type_name::<Self>(),
              #variant_label,
            );
          }
        }
      });
      quote! {
        match self {
          #(#arms),*
        }
      }
    }
    Data::Union(_) => {
      return quote! {
        compile_error!("DevtoolsInspectable can only be derived for structs and enums.");
      }
      .into();
    }
  };

  quote! {
    impl #impl_generics ::lurq::app::component::DevtoolsInspectable for #struct_name #ty_generics #where_clause {
      fn inspect(&self, formatter: &mut ::lurq::app::component::DevtoolsFormatter<'_>) {
        let _ = &mut *formatter;
        #write_info
      }
    }

    #register
  }
  .into()
}

#[proc_macro_derive(PersistentValue)]
pub fn derive_persistent_value(input: TokenStream) -> TokenStream {
  let input = parse_macro_input!(input as DeriveInput);

  let struct_name = input.ident;
  let mut generics = input.generics;

  let fields = match input.data {
    Data::Struct(data_struct) => data_struct.fields,
    Data::Enum(_) | Data::Union(_) => {
      return quote! {
        compile_error!("PersistentValue can only be derived for structs.");
      }
      .into();
    }
  };

  let field_tys = fields.iter().map(|field| field.ty.clone()).collect::<Vec<_>>();
  {
    let where_clause = generics.make_where_clause();
    for field_ty in &field_tys {
      where_clause.predicates.push(parse_quote! {
        #field_ty: ::lurq::persistent_storage::PersistentValue + ::lurq::persistent_storage::IntoPersistentValue
      });
    }
  }

  let field_count = field_tys.len();
  let encode_fields = persistent_encode_fields(&fields);
  let field_labels = persistent_field_labels(&fields);
  let decode_body = persistent_decode_body(&fields, &field_tys);

  let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();

  quote! {
    impl #impl_generics ::lurq::persistent_storage::IntoPersistentValue for #struct_name #ty_generics #where_clause {
      fn encode_persistent_value(self) -> ::std::vec::Vec<u8> {
        let mut bytes = ::lurq::persistent_storage::derive_support::begin_struct(
          ::std::any::type_name::<Self>(),
          #field_count,
        );
        #encode_fields
        #field_labels
        bytes
      }
    }

    impl #impl_generics ::lurq::persistent_storage::PersistentValue for #struct_name #ty_generics #where_clause {
      fn decode_persistent_value(bytes: &[u8]) -> ::std::option::Option<Self> {
        let mut cursor = ::lurq::persistent_storage::derive_support::DecodeCursor::new(
          bytes,
          ::std::any::type_name::<Self>(),
          #field_count,
        )?;
        let value = #decode_body;
        cursor.finish()?;
        ::std::option::Option::Some(value)
      }
    }
  }
  .into()
}

fn persistent_encode_fields(fields: &Fields) -> proc_macro2::TokenStream {
  match fields {
    Fields::Named(fields) => {
      let pushes = fields.named.iter().map(|field| {
        let field_name = field.ident.as_ref().expect("named field should have an ident");
        quote! {
          ::lurq::persistent_storage::derive_support::push_field(&mut bytes, self.#field_name);
        }
      });
      quote! {
        #(#pushes)*
      }
    }
    Fields::Unnamed(fields) => {
      let pushes = fields.unnamed.iter().enumerate().map(|(index, _)| {
        let field_index = syn::Index::from(index);
        quote! {
          ::lurq::persistent_storage::derive_support::push_field(&mut bytes, self.#field_index);
        }
      });
      quote! {
        #(#pushes)*
      }
    }
    Fields::Unit => quote! {},
  }
}

fn persistent_field_labels(fields: &Fields) -> proc_macro2::TokenStream {
  let labels = match fields {
    Fields::Named(fields) => fields
      .named
      .iter()
      .map(|field| {
        field
          .ident
          .as_ref()
          .expect("named field should have an ident")
          .to_string()
      })
      .collect::<Vec<_>>(),
    Fields::Unnamed(fields) => (0..fields.unnamed.len())
      .map(|index| index.to_string())
      .collect::<Vec<_>>(),
    Fields::Unit => Vec::new(),
  };

  quote! {
    ::lurq::persistent_storage::derive_support::push_field_names(&mut bytes, &[#(#labels),*]);
  }
}

fn persistent_decode_body(fields: &Fields, field_tys: &[Type]) -> proc_macro2::TokenStream {
  match fields {
    Fields::Named(fields) => {
      let entries = fields.named.iter().zip(field_tys.iter()).map(|(field, field_ty)| {
        let field_name = field.ident.as_ref().expect("named field should have an ident");
        quote! {
          #field_name: cursor.read_field::<#field_ty>()?
        }
      });
      quote! {
        Self {
          #(#entries),*
        }
      }
    }
    Fields::Unnamed(_) => {
      let entries = field_tys.iter().map(|field_ty| {
        quote! {
          cursor.read_field::<#field_ty>()?
        }
      });
      quote! {
        Self(#(#entries),*)
      }
    }
    Fields::Unit => quote! { Self },
  }
}

fn devtools_inspectable_struct_entries(fields: Fields) -> proc_macro2::TokenStream {
  match fields {
    Fields::Named(fields) => {
      let entries = fields
        .named
        .into_iter()
        .filter(|field| !has_devtools_ignore(field))
        .map(|field| {
          let field_name = field.ident.expect("named field should have an ident");
          let field_label = field_name.to_string();
          let field_ty = field.ty;
          let value = devtools_value_expr(&field_ty, quote! { &self.#field_name });
          if let Some(value) = value {
            quote! {
              debug_struct.field_value(
                #field_label,
                ::std::any::type_name::<#field_ty>(),
                #value,
              );
            }
          } else {
            // Whether the field's type writes itself is found where the struct is compiled, so a field
            // DevTools cannot read does not stop the derive: it shows its type alone.
            quote! {
              debug_struct.field_probed(
                #field_label,
                ::std::any::type_name::<#field_ty>(),
                {
                  #[allow(unused_imports)]
                  use ::lurq::app::component::probe::{Inspected as _, Uninspected as _};
                  (&::lurq::app::component::probe::Probe(&self.#field_name)).devtools_children()
                },
              );
            }
          }
        });
      quote! {
        let mut debug_struct = formatter.debug_struct(::std::any::type_name::<Self>());
        #(#entries)*
        debug_struct.finish();
      }
    }
    Fields::Unnamed(fields) => {
      let entries = fields
        .unnamed
        .into_iter()
        .enumerate()
        .filter(|(_, field)| !has_devtools_ignore(field))
        .map(|(index, field)| {
          let field_ty = field.ty;
          let field_index = syn::Index::from(index);
          let value = devtools_value_expr(&field_ty, quote! { &self.#field_index });
          if let Some(value) = value {
            quote! {
              debug_tuple.field_value(
                ::std::any::type_name::<#field_ty>(),
                #value,
              );
            }
          } else {
            quote! {
              debug_tuple.field_probed(
                ::std::any::type_name::<#field_ty>(),
                {
                  #[allow(unused_imports)]
                  use ::lurq::app::component::probe::{Inspected as _, Uninspected as _};
                  (&::lurq::app::component::probe::Probe(&self.#field_index)).devtools_children()
                },
              );
            }
          }
        });
      quote! {
        let mut debug_tuple = formatter.debug_tuple(::std::any::type_name::<Self>());
        #(#entries)*
        debug_tuple.finish();
      }
    }
    Fields::Unit => quote! {},
  }
}

fn has_devtools_ignore(field: &syn::Field) -> bool {
  field.attrs.iter().any(|attr| attr.path().is_ident("devtools_ignore"))
}

fn devtools_value_expr(ty: &Type, access: proc_macro2::TokenStream) -> Option<proc_macro2::TokenStream> {
  if is_str_ref(ty) {
    return Some(quote! { ::std::format!("{:?}", #access) });
  }

  let path = match ty {
    Type::Path(path) => &path.path,
    _ => return None,
  };
  let segment = path.segments.last()?;
  let ident = segment.ident.to_string();

  if ident == "Arc" {
    return Some(quote! { ::std::format!("{:p}", ::std::sync::Arc::as_ptr(#access)) });
  }

  if is_debug_safe_path(&ident, &segment.arguments) {
    return Some(quote! { ::std::format!("{:?}", #access) });
  }

  None
}

fn is_str_ref(ty: &Type) -> bool {
  let Type::Reference(reference) = ty else {
    return false;
  };
  matches!(
    reference.elem.as_ref(),
    Type::Path(path) if path.path.is_ident("str")
  )
}

fn is_debug_safe_type(ty: &Type) -> bool {
  if is_str_ref(ty) {
    return true;
  }

  let Type::Path(path) = ty else {
    return false;
  };
  let Some(segment) = path.path.segments.last() else {
    return false;
  };
  is_debug_safe_path(&segment.ident.to_string(), &segment.arguments)
}

fn is_debug_safe_path(ident: &str, arguments: &PathArguments) -> bool {
  if matches!(
    ident,
    "bool"
      | "i8"
      | "i16"
      | "i32"
      | "i64"
      | "i128"
      | "isize"
      | "u8"
      | "u16"
      | "u32"
      | "u64"
      | "u128"
      | "usize"
      | "f32"
      | "f64"
      | "String"
      | "Signal"
  ) {
    return true;
  }

  if matches!(ident, "Option" | "Vec" | "Box") {
    return first_type_argument(arguments).is_some_and(is_debug_safe_type);
  }

  false
}

fn first_type_argument(arguments: &PathArguments) -> Option<&Type> {
  let PathArguments::AngleBracketed(AngleBracketedGenericArguments { args, .. }) = arguments else {
    return None;
  };

  args.iter().find_map(|arg| match arg {
    GenericArgument::Type(ty) => Some(ty),
    _ => None,
  })
}
