
strtod_family_reads_c99s_subject_sequences.x64:	file format elf64-x86-64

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

<floats>:
               	subq	$0x38, %rsp
               	subq	$0x20, %rsp
               	callq	<addr>
               	xorl	%esi, %esi
               	movl	%esi, (%rax)
               	leaq	<rip>, %rdi
               	callq	<addr>
               	ucomiss	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	callq	<addr>
               	cmpl	$0x0, (%rax)
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x20, %rsp
               	addq	$0x38, %rsp
               	retq
               	leaq	<rip>, %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	ucomiss	%xmm0, %xmm0
               	jp	<addr>
               	je	<addr>
               	leaq	<rip>, %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	ucomiss	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	leaq	<rip>, %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	ucomiss	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x20, %rsp
               	addq	$0x38, %rsp
               	retq
               	leaq	<rip>, %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	ucomiss	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x20, %rsp
               	addq	$0x38, %rsp
               	retq
               	callq	<addr>
               	xorl	%esi, %esi
               	movl	%esi, (%rax)
               	leaq	<rip>, %rdi
               	callq	<addr>
               	ucomiss	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	callq	<addr>
               	cmpl	$0x22, (%rax)
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x20, %rsp
               	addq	$0x38, %rsp
               	retq
               	callq	<addr>
               	xorl	%esi, %esi
               	movl	%esi, (%rax)
               	leaq	<rip>, %rdi
               	callq	<addr>
               	xorps	%xmm1, %xmm1
               	ucomiss	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	callq	<addr>
               	cmpl	$0x22, (%rax)
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x20, %rsp
               	addq	$0x38, %rsp
               	retq
               	leaq	<rip>, %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	ucomiss	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	leaq	<rip>, %rdi
               	leaq	0x40(%rsp), %rsi
               	callq	<addr>
               	fstpt	0x20(%rsp)
               	leaq	0x20(%rsp), %r9
               	leaq	0x30(%rsp), %rax
               	movabsq	$-0x4000000000000000, %rcx # imm = 0xC000000000000000
               	movq	%rcx, 0x30(%rsp)
               	movq	$0x4000, 0x38(%rsp)     # imm = 0x4000
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	0x10(%rsp)
               	fldt	(%rsp)
               	fucompi	%st(1), %st
               	fstp	%st(0)
               	movl	$0x1, %eax
               	jp	<addr>
               	seta	%al
               	sbbl	%ecx, %ecx
               	movzbl	%al, %eax
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	movq	0x40(%rsp), %rax
               	cmpb	$0x78, (%rax)
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x20, %rsp
               	addq	$0x38, %rsp
               	retq
               	leaq	<rip>, %rdi
               	leaq	0x48(%rsp), %rsi
               	callq	<addr>
               	ucomiss	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movq	0x48(%rsp), %rax
               	cmpl	$0x78, (%rax)
               	jne	<addr>
               	leaq	<rip>, %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	fstpt	0x20(%rsp)
               	leaq	0x20(%rsp), %r9
               	leaq	0x30(%rsp), %rax
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	movq	%rcx, 0x30(%rsp)
               	movq	$0x4002, 0x38(%rsp)     # imm = 0x4002
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	0x10(%rsp)
               	fldt	(%rsp)
               	fucompi	%st(1), %st
               	fstp	%st(0)
               	movl	$0x1, %eax
               	jp	<addr>
               	seta	%al
               	sbbl	%ecx, %ecx
               	movzbl	%al, %eax
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x20, %rsp
               	addq	$0x38, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x20, %rsp
               	addq	$0x38, %rsp
               	retq

<main>:
               	subq	$0xa8, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%r15d, %r15d
               	leaq	<rip>, %rax # <addr>
               	movq	%r15, %rcx
               	shlq	$0x5, %rcx
               	leaq	(%rax,%rcx), %rbp
               	movq	(%rbp), %rsi
               	leaq	0x40(%rsp), %rdi
               	movl	$0x20, %edx
               	callq	<addr>
               	xorl	%ebx, %ebx
               	jmp	<addr>
               	incq	%rbx
               	nopl	(%rax)
               	cmpl	$0x3, %ebx
               	jge	<addr>
               	movl	0x8(%rbp), %r14d
               	callq	<addr>
               	movl	$0x0, (%rax)
               	nopl	(%rax,%rax)
               	testl	%ebx, %ebx
               	jne	<addr>
               	movq	(%rbp), %rdi
               	leaq	0x38(%rsp), %rsi
               	callq	<addr>
               	movq	0x38(%rsp), %r14
               	subl	(%rbp), %r14d
               	movsd	%xmm0, 0x28(%rsp)
               	callq	<addr>
               	movsd	0x28(%rsp), %xmm0
               	cmpl	$0x22, (%rax)
               	sete	%sil
               	movzbq	%sil, %rsi
               	movq	0x10(%rbp), %rax
               	movq	%xmm0, %rdx
               	cmpq	$-0x1, %rax
               	jne	<addr>
               	ucomisd	%xmm0, %xmm0
               	setne	%al
               	movzbq	%al, %rax
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rax
               	testl	%eax, %eax
               	je	<addr>
               	cmpl	0x8(%rbp), %r14d
               	jne	<addr>
               	cmpl	$0x2, %ebx
               	jge	<addr>
               	movl	0x18(%rbp), %eax
               	nop
               	testl	%eax, %eax
               	jl	<addr>
               	cmpl	%eax, %esi
               	je	<addr>
               	jmp	<addr>
               	cmpq	%rax, %rdx
               	sete	%al
               	movzbq	%al, %rax
               	jmp	<addr>
               	nop
               	cmpl	$0x1, %ebx
               	jne	<addr>
               	leaq	0x40(%rsp), %rdi
               	leaq	0x30(%rsp), %rsi
               	callq	<addr>
               	movq	0x30(%rsp), %r14
               	leaq	0x40(%rsp), %rax
               	subq	%rax, %r14
               	sarq	$0x2, %r14
               	jmp	<addr>
               	movq	(%rbp), %rdi
               	callq	<addr>
               	jmp	<addr>
               	leaq	0x1(%rbx), %rax
               	nopl	(%rax)
               	testq	%rax, %rax
               	je	<addr>
               	jmp	<addr>
               	xorl	%eax, %eax
               	incq	%r15
               	cmpl	$0x24, %r15d
               	jb	<addr>
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	addl	$0xc8, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	addq	$0xa8, %rsp
               	retq
               	movq	<rip>, %rsi # <addr>
               	movl	$0x1, %edi
               	callq	<addr>
               	testq	%rax, %rax
               	jne	<addr>
               	movq	<rip>, %rsi # <addr>
               	movl	$0x1, %edi
               	callq	<addr>
               	testq	%rax, %rax
               	jne	<addr>
               	movq	<rip>, %rsi # <addr>
               	movl	$0x1, %edi
               	callq	<addr>
               	testq	%rax, %rax
               	jne	<addr>
               	movq	<rip>, %rsi # <addr>
               	movl	$0x1, %edi
               	callq	<addr>
               	testq	%rax, %rax
               	jne	<addr>
               	xorl	%ebx, %ebx
               	movl	$0x1, %edi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	testq	%rbx, %rbx
               	je	<addr>
               	leal	0xdc(%rbx), %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	addq	$0xa8, %rsp
               	retq
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	addq	$0xa8, %rsp
               	retq
               	callq	<addr>
               	movq	(%rax), %rax
               	cmpb	$0x2c, (%rax)
               	jne	<addr>
               	leaq	<rip>, %rdi
               	leaq	0xb8(%rsp), %rsi
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movq	0xb8(%rsp), %rax
               	cmpb	$0x0, (%rax)
               	je	<addr>
               	movl	$0x1, %ebx
               	jmp	<addr>
               	leaq	<rip>, %rdi
               	leaq	0xb8(%rsp), %rsi
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movq	0xb8(%rsp), %rax
               	cmpb	$0x2e, (%rax)
               	je	<addr>
               	movl	$0x2, %ebx
               	jmp	<addr>
               	leaq	<rip>, %rdi
               	leaq	0xb8(%rsp), %rsi
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movq	0xb8(%rsp), %rax
               	cmpb	$0x0, (%rax)
               	jne	<addr>
               	leaq	<rip>, %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x3, %ebx
               	jmp	<addr>
               	xorl	%ebx, %ebx
               	jmp	<addr>
               	xorl	%ebx, %ebx
               	jmp	<addr>
               	movl	%r15d, %ecx
               	shll	$0x2, %ecx
               	addl	%ecx, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	addq	$0xa8, %rsp
               	retq
