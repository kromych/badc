
computed_goto_const_static_table.x64:	file format elf64-x86-64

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

<interp_ptr_const>:
               	xorl	%eax, %eax
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x1, %ecx
               	movzbq	(%rdi), %rdx
               	movq	(%rsi,%rdx,8), %rdx
               	jmpq	*%rdx
               	leaq	0x1(%rcx), %rdx
               	movzbq	(%rdi,%rcx), %r8
               	addl	%r8d, %eax
               	leaq	0x1(%rdx), %r8
               	movzbq	0x1(%rdi,%rcx), %rcx
               	movq	(%rsi,%rcx,8), %rdx
               	movq	%r8, %rcx
               	jmpq	*%rdx
               	leaq	0x1(%rcx), %rdx
               	movzbq	(%rdi,%rcx), %r8
               	subl	%r8d, %eax
               	leaq	0x1(%rdx), %r8
               	movzbq	0x1(%rdi,%rcx), %rcx
               	movq	(%rsi,%rcx,8), %rdx
               	movq	%r8, %rcx
               	jmpq	*%rdx
               	addl	%eax, %eax
               	leaq	0x1(%rcx), %r8
               	movzbq	(%rdi,%rcx), %rcx
               	movq	(%rsi,%rcx,8), %rdx
               	movq	%r8, %rcx
               	jmpq	*%rdx
               	retq

<interp_decl_const>:
               	xorl	%eax, %eax
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x1, %ecx
               	movzbq	(%rdi), %rdx
               	movq	(%rsi,%rdx,8), %rdx
               	jmpq	*%rdx
               	leaq	0x1(%rcx), %rdx
               	movzbq	(%rdi,%rcx), %r8
               	addl	%r8d, %eax
               	leaq	0x1(%rdx), %r8
               	movzbq	0x1(%rdi,%rcx), %rcx
               	movq	(%rsi,%rcx,8), %rdx
               	movq	%r8, %rcx
               	jmpq	*%rdx
               	leaq	0x1(%rcx), %rdx
               	movzbq	(%rdi,%rcx), %r8
               	subl	%r8d, %eax
               	leaq	0x1(%rdx), %r8
               	movzbq	0x1(%rdi,%rcx), %rcx
               	movq	(%rsi,%rcx,8), %rdx
               	movq	%r8, %rcx
               	jmpq	*%rdx
               	addl	%eax, %eax
               	leaq	0x1(%rcx), %r8
               	movzbq	(%rdi,%rcx), %rcx
               	movq	(%rsi,%rcx,8), %rdx
               	movq	%r8, %rcx
               	jmpq	*%rdx
               	retq

<interp_long>:
               	xorl	%eax, %eax
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x1, %ecx
               	movzbq	(%rdi), %rdx
               	movq	(%rsi,%rdx,8), %rdx
               	jmpq	*%rdx
               	leaq	0x1(%rcx), %rdx
               	movzbq	(%rdi,%rcx), %r8
               	addl	%r8d, %eax
               	leaq	0x1(%rdx), %r8
               	movzbq	0x1(%rdi,%rcx), %rcx
               	movq	(%rsi,%rcx,8), %rdx
               	movq	%r8, %rcx
               	jmpq	*%rdx
               	leaq	0x1(%rcx), %rdx
               	movzbq	(%rdi,%rcx), %r8
               	subl	%r8d, %eax
               	leaq	0x1(%rdx), %r8
               	movzbq	0x1(%rdi,%rcx), %rcx
               	movq	(%rsi,%rcx,8), %rdx
               	movq	%r8, %rcx
               	jmpq	*%rdx
               	addl	%eax, %eax
               	leaq	0x1(%rcx), %r8
               	movzbq	(%rdi,%rcx), %rcx
               	movq	(%rsi,%rcx,8), %rdx
               	movq	%r8, %rcx
               	jmpq	*%rdx
               	retq

<main>:
               	pushq	%rax
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	cmpl	$0x7, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	cmpl	$0xa, %eax
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	cmpl	$0x7, %eax
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	cmpl	$0x7, %eax
               	je	<addr>
               	movl	$0x4, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	cmpl	$0xa, %eax
               	je	<addr>
               	movl	$0x5, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	cmpl	$0x7, %eax
               	je	<addr>
               	movl	$0x6, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	cmpl	$0xa, %eax
               	je	<addr>
               	movl	$0x7, %eax
               	popq	%r11
               	retq
               	movq	<rip>, %rax # <addr>
               	movq	(%rax), %rax
               	movl	(%rax), %eax
               	cmpl	$0x1, %eax
               	je	<addr>
               	movl	$0x8, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rax # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	movl	(%rax), %eax
               	cmpl	$0x2, %eax
               	je	<addr>
               	movl	$0x9, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	popq	%r11
               	retq
