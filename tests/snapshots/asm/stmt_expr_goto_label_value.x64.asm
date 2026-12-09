
stmt_expr_goto_label_value.x64:	file format elf64-x86-64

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
               	subq	$0x28, %rsp
               	leaq	0x10(%rsp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	xorl	%edx, %edx
               	movq	%rdx, %r8
               	movq	%rdx, %r9
               	movq	%rdx, %r10
               	jmp	<addr>
               	incl	%r8d
               	cmpl	$0x64, %edx
               	jae	<addr>
               	cmpl	$0xc8, %r8d
               	jae	<addr>
               	incq	%r9
               	addq	%rdx, %r10
               	leaq	0x1(%rdx), %rsi
               	movl	$0x64, %edx
               	cmpl	$0x64, %esi
               	jae	<addr>
               	movq	%rsi, %rcx
               	shrq	$0x6, %rcx
               	movq	0x10(%rsp,%rcx,8), %rax
               	movq	$-0x1, %r11
               	andq	$0x3f, %rsi
               	shlxq	%rsi, %r11, %rsi
               	andq	%rsi, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	0x1(%rcx), %rsi
               	movq	%rsi, %rax
               	shlq	$0x6, %rax
               	cmpq	$0x64, %rax
               	jae	<addr>
               	movq	0x18(%rsp,%rcx,8), %rax
               	movq	%rsi, %rcx
               	testq	%rax, %rax
               	je	<addr>
               	shlq	$0x6, %rcx
               	movq	%r10, (%rsp)
               	movl	$0x40, %r10d
               	bsfq	%rax, %rax
               	cmovel	%r10d, %eax
               	addq	%rcx, %rax
               	cmpq	$0x64, %rax
               	cmovbeq	%rax, %rdx
               	movq	(%rsp), %r10
               	nopl	(%rax)
               	jmp	<addr>
               	cmpq	$0x5, %r9
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x28, %rsp
               	retq
               	cmpq	$0xcb, %r10
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0x28, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x28, %rsp
               	retq
