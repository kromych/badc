
struct_copy_comma_side_effect.x64:	file format elf64-x86-64

Disassembly of section .text:

<_start>:
               	xorl	%ebp, %ebp
               	movq	%rsp, %rdi
               	movl	$<entry_off>, %esi
               	callq	<addr>
               	ud2
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3

<main>:
               	leaq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	movl	%eax, <rip> # <addr>
               	leaq	<rip>, %rcx # <addr>
               	movq	(%rcx), %r10
               	movq	%r10, (%rdx)
               	movl	0x8(%rcx), %r10d
               	movl	%r10d, 0x8(%rdx)
               	movl	$0x9, <rip> # <addr>
               	cmpl	$0xf, <rip> # <addr>
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movl	%eax, <rip> # <addr>
               	movl	$0x3, %esi
               	movq	(%rcx), %r10
               	movq	%r10, (%rdi)
               	movl	0x8(%rcx), %r10d
               	movl	%r10d, 0x8(%rdi)
               	movb	%sil, <rip> # <addr>
               	cmpl	$0xf, <rip> # <addr>
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	movl	%eax, <rip> # <addr>
               	movq	(%rcx), %r10
               	movq	%r10, (%rdx)
               	movl	0x8(%rcx), %r10d
               	movl	%r10d, 0x8(%rdx)
               	movb	$0x1, <rip> # <addr>
               	cmpl	$0xf, <rip> # <addr>
               	je	<addr>
               	movq	%rsi, %rax
               	retq
               	retq
