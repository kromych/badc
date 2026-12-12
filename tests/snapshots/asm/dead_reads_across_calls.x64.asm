
dead_reads_across_calls.x64:	file format elf64-x86-64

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

<ext>:
               	leaq	(%rdi,%rdi,2), %rax
               	incq	%rax
               	retq

<unread_after_call>:
               	pushq	%rbx
               	movq	%rsi, %rbx
               	imulq	%rdx, %rdi
               	callq	<addr>
               	addq	%rbx, %rax
               	popq	%rbx
               	retq

<unread_in_loop>:
               	testl	%edx, %edx
               	jle	<addr>
               	pushq	%rax
               	pushq	%r15
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %r14
               	movq	%rdx, %r15
               	xorl	%ebx, %ebx
               	movq	%rbx, %rbp
               	leaq	(%r14,%rbx), %rdi
               	nop
               	callq	<addr>
               	addq	%rax, %rbp
               	incq	%rbx
               	cmpl	%r15d, %ebx
               	jl	<addr>
               	leaq	(%rbp,%r14), %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	popq	%r11
               	retq
               	movq	%rdi, %rax
               	retq

<six>:
               	pushq	%rax
               	pushq	%r15
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %rbx
               	movq	%r9, %r14
               	movq	%rdx, %rbp
               	leaq	(%rbx,%rsi), %rax
               	addq	%rbp, %rax
               	addq	%rcx, %rax
               	addq	%r8, %rax
               	leaq	(%rax,%r14), %rdi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%r15, %rdi
               	callq	<addr>
               	imulq	$0x64, %r15, %rcx
               	addq	%rcx, %rax
               	addq	%rbx, %rax
               	addq	%rbp, %rax
               	addq	%r14, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	popq	%r11
               	retq

<digit_calls>:
               	testq	%rdi, %rdi
               	jle	<addr>
               	pushq	%rax
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%ecx, %ecx
               	movabsq	$0x6666666666666667, %rsi # imm = 0x6666666666666667
               	movq	%rdi, %rax
               	mulq	%rsi
               	movq	%rdx, %rbx
               	shrq	$0x2, %rbx
               	imulq	$0xa, %rbx, %rax
               	subq	%rax, %rdi
               	imulq	$0x7, %rcx, %rbp
               	callq	<addr>
               	leaq	(%rbp,%rax), %rcx
               	movq	%rbx, %rdi
               	nopl	(%rax)
               	testq	%rdi, %rdi
               	jg	<addr>
               	movq	%rcx, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	retq

<main>:
               	subq	$0x30, %rsp
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	movq	<rip>, %rbx # <addr>
               	movq	<rip>, %rbp # <addr>
               	movq	<rip>, %r14 # <addr>
               	movq	<rip>, %r10 # <addr>
               	movq	%r10, 0x30(%rsp)
               	movq	<rip>, %r10 # <addr>
               	movq	%r10, 0x28(%rsp)
               	movq	<rip>, %r10 # <addr>
               	movq	%r10, 0x38(%rsp)
               	movq	%rbx, %rdi
               	movq	%r14, %rdx
               	movq	%rbp, %rsi
               	callq	<addr>
               	cmpq	$0x45, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	addq	$0x30, %rsp
               	retq
               	movq	%rbx, %rdi
               	negq	%rdi
               	movq	%rbp, %rsi
               	movq	%r14, %rdx
               	callq	<addr>
               	cmpq	$-0x39, %rax
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	addq	$0x30, %rsp
               	retq
               	movq	%rbx, %rdi
               	movq	%rbp, %rsi
               	movl	$0x3, %edx
               	callq	<addr>
               	cmpq	$0x2a, %rax
               	jne	<addr>
               	movq	%rbx, %rdi
               	movq	%rbp, %rsi
               	xorl	%edx, %edx
               	callq	<addr>
               	cmpq	$0x3, %rax
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	addq	$0x30, %rsp
               	retq
               	leaq	(%rbx,%rbp), %rax
               	addq	%r14, %rax
               	addq	0x30(%rsp), %rax
               	addq	0x28(%rsp), %rax
               	addq	0x38(%rsp), %rax
               	leaq	(%rax,%rax,2), %rax
               	leaq	0x1(%rax), %rcx
               	movq	%rcx, 0x20(%rsp)
               	movq	%rbx, %rdi
               	movq	%r14, %rdx
               	movq	%rbp, %rsi
               	movq	0x30(%rsp), %rcx
               	movq	0x28(%rsp), %r8
               	movq	0x38(%rsp), %r9
               	callq	<addr>
               	movq	0x20(%rsp), %rcx
               	imulq	$0x64, %rcx, %rdx
               	leaq	(%rcx,%rcx,2), %rcx
               	incq	%rcx
               	addq	%rdx, %rcx
               	addq	%rbx, %rcx
               	addq	%r14, %rcx
               	addq	0x38(%rsp), %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	addq	$0x30, %rsp
               	retq
               	movq	<rip>, %rdi # <addr>
               	callq	<addr>
               	movl	$0xd89e, %ecx           # imm = 0xD89E
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0x5, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	addq	$0x30, %rsp
               	retq
               	movq	<rip>, %rdi # <addr>
               	callq	<addr>
               	cmpq	$0x4, %rax
               	je	<addr>
               	movl	$0x6, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	addq	$0x30, %rsp
               	retq
               	movq	$0xd89e, <rip> # imm = 0xD89E
                                                # <addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	addq	$0x30, %rsp
               	retq
