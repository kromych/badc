
file_scope_compound_literal_forms.x64:	file format elf64-x86-64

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
               	pushq	%rax
               	cmpl	$0x1, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x2, <rip> # <addr>
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%r11
               	retq
               	cmpl	$0x4, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x5, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x6, <rip> # <addr>
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%r11
               	retq
               	cmpl	$0x7, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x8, <rip> # <addr>
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%r11
               	retq
               	cmpl	$0x9, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0xa, <rip> # <addr>
               	je	<addr>
               	movl	$0x4, %eax
               	popq	%r11
               	retq
               	cmpl	$0x2a, <rip> # <addr>
               	je	<addr>
               	movl	$0xa, %eax
               	popq	%r11
               	retq
               	cmpq	$0x2b, <rip> # <addr>
               	je	<addr>
               	movl	$0xb, %eax
               	popq	%r11
               	retq
               	cmpb	$0x2c, <rip> # <addr>
               	je	<addr>
               	movl	$0xc, %eax
               	popq	%r11
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpl	$0x7d, (%rax)
               	jne	<addr>
               	cmpl	$0xfa0, 0xc(%rax)       # imm = 0xFA0
               	je	<addr>
               	movl	$0x14, %eax
               	popq	%r11
               	retq
               	movq	<rip>, %rax # <addr>
               	movq	(%rax), %rax
               	leaq	<rip>, %rcx # <addr>
               	movsbq	(%rax), %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movsbq	(%rcx), %rsi
               	cmpl	%esi, %edx
               	jne	<addr>
               	incq	%rax
               	incq	%rcx
               	movsbq	(%rax), %rdx
               	testq	%rdx, %rdx
               	jne	<addr>
               	movsbq	(%rax), %rax
               	movsbq	(%rcx), %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	0x10(%rax), %rax
               	leaq	<rip>, %rcx # <addr>
               	movsbq	(%rax), %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movsbq	(%rcx), %rsi
               	nop
               	cmpl	%esi, %edx
               	jne	<addr>
               	incq	%rax
               	incq	%rcx
               	movsbq	(%rax), %rdx
               	testq	%rdx, %rdx
               	jne	<addr>
               	movsbq	(%rax), %rax
               	movsbq	(%rcx), %rcx
               	cmpl	%ecx, %eax
               	je	<addr>
               	movl	$0x15, %eax
               	popq	%r11
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpl	$0xb, (%rax)
               	jne	<addr>
               	cmpl	$0xc, 0x4(%rax)
               	je	<addr>
               	movl	$0x16, %eax
               	popq	%r11
               	retq
               	cmpl	$0x2c, <rip> # <addr>
               	je	<addr>
               	movl	$0x1e, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	xorl	%eax, %eax
               	popq	%r11
               	retq
