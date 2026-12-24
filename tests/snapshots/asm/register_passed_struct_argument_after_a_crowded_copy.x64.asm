
register_passed_struct_argument_after_a_crowded_copy.x64:	file format elf64-x86-64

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

<join_dirs>:
               	subq	$0x48, %rsp
               	movq	%rdi, (%rsp)
               	movq	0x50(%rsp), %r10
               	movq	%r10, 0x10(%rsp)
               	movq	0x58(%rsp), %r10
               	movq	%r10, 0x18(%rsp)
               	movq	0x60(%rsp), %r10
               	movq	%r10, 0x20(%rsp)
               	movq	0x68(%rsp), %r10
               	movq	%r10, 0x28(%rsp)
               	movq	0x70(%rsp), %r10
               	movq	%r10, 0x30(%rsp)
               	movq	0x78(%rsp), %r10
               	movq	%r10, 0x38(%rsp)
               	movq	0x18(%rsp), %rax
               	addq	0x30(%rsp), %rax
               	testq	%rsi, %rsi
               	setne	%dl
               	movzbq	%dl, %rdx
               	addq	%rax, %rdx
               	movq	(%rsp), %rax
               	movq	%r8, (%rax)
               	movq	%rcx, 0x8(%rax)
               	movq	%rdx, 0x10(%rax)
               	addq	$0x48, %rsp
               	retq

<sink_dir>:
               	subq	$0x28, %rsp
               	movq	0x30(%rsp), %r10
               	movq	%r10, 0x8(%rsp)
               	movq	0x38(%rsp), %r10
               	movq	%r10, 0x10(%rsp)
               	movq	0x40(%rsp), %r10
               	movq	%r10, 0x18(%rsp)
               	movq	<rip>, %rax # <addr>
               	movslq	0x18(%rsp), %rcx
               	addq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	addq	$0x28, %rsp
               	retq

<keep_cache>:
               	movq	<rip>, %rax # <addr>
               	addq	0x8(%rdi), %rax
               	movq	%rax, <rip> # <addr>
               	retq

<f>:
               	subq	$0xf8, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	subq	$0x30, %rsp
               	movq	%rdi, 0x70(%rsp)
               	movq	0x160(%rsp), %r10
               	movq	%r10, 0x100(%rsp)
               	movq	0x168(%rsp), %r10
               	movq	%r10, 0x108(%rsp)
               	movq	0x170(%rsp), %r10
               	movq	%r10, 0x110(%rsp)
               	movq	0x178(%rsp), %r10
               	movq	%r10, 0x118(%rsp)
               	movq	0x180(%rsp), %r10
               	movq	%r10, 0x120(%rsp)
               	movq	0x188(%rsp), %r10
               	movq	%r10, 0x128(%rsp)
               	movq	0x190(%rsp), %r10
               	movq	%r10, 0x130(%rsp)
               	movq	%rcx, %r15
               	movq	%rsi, 0x88(%rsp)
               	movq	%rdx, 0x90(%rsp)
               	movq	(%r8), %rax
               	leaq	(%rax,%rax,2), %r13
               	movq	0x8(%r8), %rax
               	leaq	(%rax,%rax,4), %r12
               	imulq	$0x7, 0x10(%r8), %r10
               	movq	%r10, 0x68(%rsp)
               	movq	0x18(%r8), %rax
               	leaq	(%rax,%rax,8), %r10
               	movq	%r10, 0x60(%rsp)
               	leaq	0x100(%rsp), %rcx
               	leaq	0xc8(%rsp), %rax
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	movups	0x10(%rcx), %xmm14
               	movups	%xmm14, 0x10(%rax)
               	movups	0x20(%rcx), %xmm14
               	movups	%xmm14, 0x20(%rax)
               	movq	0x30(%rcx), %r10
               	movq	%r10, 0x30(%rax)
               	addq	$0x20, %rax
               	movq	(%rax), %rbx
               	movq	0x8(%rax), %rbp
               	movl	0x10(%rax), %ecx
               	movl	0x14(%rax), %r14d
               	movq	%rbx, 0x98(%rsp)
               	movq	%rbp, 0xa0(%rsp)
               	movl	%ecx, 0xa8(%rsp)
               	movl	%r14d, 0xac(%rsp)
               	movq	<rip>, %rax # <addr>
               	leaq	0x98(%rsp), %rdi
               	callq	*%rax
               	movq	<rip>, %rax # <addr>
               	leaq	0xb0(%rsp), %r9
               	movq	%rbx, 0xb0(%rsp)
               	movq	%rbp, 0xb8(%rsp)
               	movl	%r15d, 0xc0(%rsp)
               	movl	%r14d, 0xc4(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	callq	*%rax
               	leaq	0xc8(%rsp), %rax
               	leaq	0x20(%rax), %r9
               	movq	(%r9), %rax
               	movq	0x8(%r9), %rdi
               	movl	0x10(%r9), %r10d
               	movl	0x14(%r9), %r11d
               	leaq	<rip>, %rcx # <addr>
               	movl	$0x1, %r8d
               	movq	<rip>, %rbx # <addr>
               	movq	0x88(%rsp), %rsi
               	movq	0x90(%rsp), %rdx
               	leaq	0xb0(%rsp), %rbp
               	movq	%rax, 0xb0(%rsp)
               	movq	%rdi, 0xb8(%rsp)
               	movl	%r10d, 0xc0(%rsp)
               	movl	%r11d, 0xc4(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	%rbp, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x20(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x28(%rsp)
               	leaq	0x138(%rsp), %rdi
               	callq	*%rbx
               	movq	0x138(%rsp), %rcx
               	movq	0x140(%rsp), %rdx
               	movq	0x148(%rsp), %rsi
               	movq	%r13, %rax
               	xorq	%r12, %rax
               	xorq	0x68(%rsp), %rax
               	xorq	0x60(%rsp), %rax
               	addq	%rax, %rsi
               	movq	0x70(%rsp), %rax
               	movq	%rcx, (%rax)
               	movq	%rdx, 0x8(%rax)
               	movq	%rsi, 0x10(%rax)
               	addq	$0x30, %rsp
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0xf8, %rsp
               	retq

<main>:
               	subq	$0x68, %rsp
               	subq	$0x40, %rsp
               	leaq	0x68(%rsp), %r9
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%r9)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%r9)
               	movups	0x20(%rax), %xmm14
               	movups	%xmm14, 0x20(%r9)
               	movq	0x30(%rax), %r10
               	movq	%r10, 0x30(%r9)
               	xorl	%esi, %esi
               	leaq	0x48(%rsp), %rcx
               	leaq	<rip>, %rax # <addr>
               	movl	(%rax), %r10d
               	movl	%r10d, (%rcx)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	movq	0x20(%r10), %r11
               	movq	%r11, 0x20(%rsp)
               	movq	0x28(%r10), %r11
               	movq	%r11, 0x28(%rsp)
               	movq	0x30(%r10), %r11
               	movq	%r11, 0x30(%rsp)
               	movq	%rsi, %rdx
               	leaq	0x50(%rsp), %rdi
               	leaq	<rip>, %r8 # <addr>
               	movl	(%rcx), %ecx
               	callq	<addr>
               	movq	0x50(%rsp), %rax
               	movq	0x58(%rsp), %rsi
               	movq	0x60(%rsp), %rdx
               	cmpq	$0x1, %rax
               	sete	%cl
               	movzbq	%cl, %rcx
               	xorl	%eax, %eax
               	testq	%rcx, %rcx
               	je	<addr>
               	leaq	<rip>, %rcx # <addr>
               	cmpq	%rcx, %rsi
               	sete	%cl
               	movzbq	%cl, %rcx
               	cmpq	$0x46, %rdx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testq	%rcx, %rcx
               	cmoveq	%rax, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	cmpq	$0xc, <rip> # <addr>
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	addq	$0x40, %rsp
               	addq	$0x68, %rsp
               	retq
               	movq	%rax, %rcx
               	jmp	<addr>
