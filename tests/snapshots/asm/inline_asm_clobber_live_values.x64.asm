
inline_asm_clobber_live_values.x64:	file format elf64-x86-64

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

<spread>:
               	subq	$0x48, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	pushq	%rbp
               	leaq	0x1(%rdi), %r10
               	movq	%r10, 0x38(%rsp)
               	leaq	0x2(%rdi), %rbp
               	leaq	0x3(%rdi), %r10
               	movq	%r10, 0x68(%rsp)
               	leaq	0x4(%rdi), %r10
               	movq	%r10, 0x60(%rsp)
               	leaq	0x5(%rdi), %r10
               	movq	%r10, 0x58(%rsp)
               	leaq	0x6(%rdi), %r10
               	movq	%r10, 0x50(%rsp)
               	leaq	0x7(%rdi), %r10
               	movq	%r10, 0x48(%rsp)
               	leaq	0x8(%rdi), %r10
               	movq	%r10, 0x40(%rsp)
               	xorl	%eax, %eax
               	xorl	%ecx, %ecx
               	xorl	%edx, %edx
               	xorl	%esi, %esi
               	xorl	%edi, %edi
               	xorq	%r8, %r8
               	xorq	%r9, %r9
               	xorq	%r10, %r10
               	xorq	%r11, %r11
               	xorl	%ebx, %ebx
               	xorq	%r12, %r12
               	xorq	%r13, %r13
               	xorq	%r14, %r14
               	xorq	%r15, %r15
               	shlq	%rbp
               	movq	0x38(%rsp), %rax
               	addq	%rbp, %rax
               	movq	0x68(%rsp), %r10
               	shlq	$0x2, %r10
               	movq	%r10, 0x68(%rsp)
               	addq	0x68(%rsp), %rax
               	movq	0x60(%rsp), %r10
               	shlq	$0x3, %r10
               	movq	%r10, 0x60(%rsp)
               	addq	0x60(%rsp), %rax
               	movq	0x58(%rsp), %r10
               	shlq	$0x4, %r10
               	movq	%r10, 0x58(%rsp)
               	addq	0x58(%rsp), %rax
               	movq	0x50(%rsp), %r10
               	shlq	$0x5, %r10
               	movq	%r10, 0x50(%rsp)
               	addq	0x50(%rsp), %rax
               	movq	0x48(%rsp), %r10
               	shlq	$0x6, %r10
               	movq	%r10, 0x48(%rsp)
               	addq	0x48(%rsp), %rax
               	movq	0x40(%rsp), %r10
               	shlq	$0x7, %r10
               	movq	%r10, 0x40(%rsp)
               	addq	0x40(%rsp), %rax
               	popq	%rbp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq

<branchy>:
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	pushq	%rbp
               	leaq	(%rdi,%rdi,2), %rax
               	leaq	0x1(%rax), %rbp
               	testl	%esi, %esi
               	je	<addr>
               	xorl	%eax, %eax
               	xorl	%ecx, %ecx
               	xorl	%edx, %edx
               	xorl	%esi, %esi
               	xorl	%edi, %edi
               	xorq	%r8, %r8
               	xorq	%r9, %r9
               	xorq	%r10, %r10
               	xorq	%r11, %r11
               	xorl	%ebx, %ebx
               	xorq	%r12, %r12
               	xorq	%r13, %r13
               	xorq	%r14, %r14
               	xorq	%r15, %r15
               	movq	%rbp, %rax
               	popq	%rbp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	retq

<carried>:
               	testq	%rdi, %rdi
               	jle	<addr>
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %r14
               	xorl	%ebx, %ebx
               	movq	%rbx, %rbp
               	movq	%rbx, %rax
               	imulq	%rbx, %rax
               	addq	%rax, %rbp
               	xorl	%eax, %eax
               	xorl	%ecx, %ecx
               	xorl	%edx, %edx
               	xorl	%esi, %esi
               	xorl	%edi, %edi
               	xorq	%r8, %r8
               	xorq	%r9, %r9
               	xorq	%r10, %r10
               	xorq	%r11, %r11
               	incq	%rbx
               	nopl	(%rax,%rax)
               	cmpq	%r14, %rbx
               	jl	<addr>
               	movq	%rbp, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	retq
               	xorl	%eax, %eax
               	retq

<jumped>:
               	pushq	%rbx
               	pushq	%rbp
               	movslq	%esi, %rsi
               	leaq	(%rdi,%rdi,4), %rax
               	leaq	0x3(%rax), %rbp
               	movq	%rsi, %rbx
               	testl	%ebx, %ebx
               	je	<addr>
               	xorl	%eax, %eax
               	xorl	%ecx, %ecx
               	xorl	%edx, %edx
               	xorl	%esi, %esi
               	xorl	%edi, %edi
               	xorq	%r8, %r8
               	xorq	%r9, %r9
               	xorq	%r10, %r10
               	xorq	%r11, %r11
               	jmp	<addr>
               	xorl	%eax, %eax
               	xorl	%ecx, %ecx
               	xorl	%edx, %edx
               	xorl	%esi, %esi
               	xorl	%edi, %edi
               	xorq	%r8, %r8
               	xorq	%r9, %r9
               	xorq	%r10, %r10
               	xorq	%r11, %r11
               	movq	%rbp, %rax
               	popq	%rbp
               	popq	%rbx
               	retq
               	leaq	0x1(%rbp), %rax
               	popq	%rbp
               	popq	%rbx
               	retq

<main>:
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%eax, %eax
               	xorl	%ecx, %ecx
               	xorl	%edx, %edx
               	xorl	%esi, %esi
               	xorl	%edi, %edi
               	xorq	%r8, %r8
               	xorq	%r9, %r9
               	xorq	%r10, %r10
               	xorq	%r11, %r11
               	xorl	%ebx, %ebx
               	xorq	%r12, %r12
               	xorq	%r13, %r13
               	xorq	%r14, %r14
               	xorq	%r15, %r15
               	xorl	%eax, %eax
               	xorl	%ecx, %ecx
               	xorl	%edx, %edx
               	xorl	%esi, %esi
               	xorl	%edi, %edi
               	xorq	%r8, %r8
               	xorq	%r9, %r9
               	xorq	%r10, %r10
               	xorq	%r11, %r11
               	xorl	%ebx, %ebx
               	xorq	%r12, %r12
               	xorq	%r13, %r13
               	xorq	%r14, %r14
               	xorq	%r15, %r15
               	xorl	%ebx, %ebx
               	movq	%rbx, %rbp
               	movq	%rbx, %rax
               	imulq	%rbx, %rax
               	addq	%rax, %rbp
               	xorl	%eax, %eax
               	xorl	%ecx, %ecx
               	xorl	%edx, %edx
               	xorl	%esi, %esi
               	xorl	%edi, %edi
               	xorq	%r8, %r8
               	xorq	%r9, %r9
               	xorq	%r10, %r10
               	xorq	%r11, %r11
               	incq	%rbx
               	nopw	(%rax,%rax)
               	cmpl	$0xa, %ebx
               	jl	<addr>
               	cmpq	$0x11d, %rbp            # imm = 0x11D
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	retq
               	xorl	%ebx, %ebx
               	testl	%ebx, %ebx
               	je	<addr>
               	xorl	%eax, %eax
               	xorl	%ecx, %ecx
               	xorl	%edx, %edx
               	xorl	%esi, %esi
               	xorl	%edi, %edi
               	xorq	%r8, %r8
               	xorq	%r9, %r9
               	xorq	%r10, %r10
               	xorq	%r11, %r11
               	jmp	<addr>
               	xorl	%eax, %eax
               	xorl	%ecx, %ecx
               	xorl	%edx, %edx
               	xorl	%esi, %esi
               	xorl	%edi, %edi
               	xorq	%r8, %r8
               	xorq	%r9, %r9
               	xorq	%r10, %r10
               	xorq	%r11, %r11
               	movl	$0x1, %ebx
               	testl	%ebx, %ebx
               	je	<addr>
               	xorl	%eax, %eax
               	xorl	%ecx, %ecx
               	xorl	%edx, %edx
               	xorl	%esi, %esi
               	xorl	%edi, %edi
               	xorq	%r8, %r8
               	xorq	%r9, %r9
               	xorq	%r10, %r10
               	xorq	%r11, %r11
               	jmp	<addr>
               	xorl	%eax, %eax
               	xorl	%ecx, %ecx
               	xorl	%edx, %edx
               	xorl	%esi, %esi
               	xorl	%edi, %edi
               	xorq	%r8, %r8
               	xorq	%r9, %r9
               	xorq	%r10, %r10
               	xorq	%r11, %r11
               	movl	$0x4, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	retq
               	movl	$0x2a, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	retq
               	jmp	<addr>
