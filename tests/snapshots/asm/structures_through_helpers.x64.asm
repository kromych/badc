
structures_through_helpers.x64:	file format elf64-x86-64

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

<pairs>:
               	testl	%edi, %edi
               	jle	<addr>
               	subq	$0x18, %rsp
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %r11
               	movabsq	$0x3ff0000000000000, %rcx # imm = 0x3FF0000000000000
               	movabsq	$0x4000000000000000, %rbp # imm = 0x4000000000000000
               	xorl	%eax, %eax
               	movabsq	$0x4008000000000000, %rdx # imm = 0x4008000000000000
               	movabsq	$0x4010000000000000, %rsi # imm = 0x4010000000000000
               	movl	$0x1, %r8d
               	movq	%r11, 0x10(%rsp)
               	movq	%rbp, %rdi
               	movq	%rax, %rbx
               	xorps	%xmm0, %xmm0
               	movq	0x10(%rsp), %r11
               	jmp	<addr>
               	movq	%rcx, %xmm1
               	movq	%rsi, %xmm2
               	movq	%rbp, %xmm15
               	vfmadd132sd	%xmm15, %xmm2, %xmm1 # xmm1 = (xmm1 * xmm15) + xmm2
               	movslq	%eax, %r9
               	xorps	%xmm2, %xmm2
               	cvtsi2sd	%r9, %xmm2
               	subsd	%xmm2, %xmm1
               	movslq	%r8d, %r9
               	xorps	%xmm2, %xmm2
               	cvtsi2sd	%r9, %xmm2
               	vfmadd231sd	<rip>, %xmm2, %xmm1 # xmm1 = (xmm2 * mem) + xmm1
               	addsd	%xmm1, %xmm0
               	incq	%rbx
               	cmpl	%r11d, %ebx
               	jge	<addr>
               	movq	%r8, %r10
               	shrq	$0x20, %r10
               	movslq	%r8d, %r8
               	leaq	0x1(%r8), %r9
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rbx, %xmm1
               	shlq	$0x20, %r10
               	orq	%r10, %r9
               	movq	%rdx, %xmm2
               	addsd	%xmm1, %xmm2
               	movq	%xmm2, %rdx
               	movq	%rdi, %xmm2
               	subsd	%xmm1, %xmm2
               	movq	%xmm2, %rdi
               	testb	$0x1, %r9b
               	je	<addr>
               	movq	%rax, %r8
               	movq	%r9, %rax
               	xchgq	%rsi, %rdi
               	xchgq	%rdx, %rcx
               	jmp	<addr>
               	movq	%rax, %r8
               	shrq	$0x20, %r8
               	movslq	%eax, %rax
               	leaq	0x1(%rax), %r10
               	shlq	$0x20, %r8
               	orq	%r8, %r10
               	movq	%r10, %rax
               	movq	%r9, %r8
               	jmp	<addr>
               	popq	%rbx
               	popq	%rbp
               	addq	$0x18, %rsp
               	retq
               	xorps	%xmm0, %xmm0
               	retq

<pairs_by_hand>:
               	movl	$0x1, %edx
               	xorl	%r8d, %r8d
               	movq	%r8, %rax
               	xorps	%xmm0, %xmm0
               	movabsq	$0x4010000000000000, %r11 # imm = 0x4010000000000000
               	movq	%r11, %xmm1
               	movabsq	$0x4008000000000000, %r11 # imm = 0x4008000000000000
               	movq	%r11, %xmm3
               	movabsq	$0x4000000000000000, %r11 # imm = 0x4000000000000000
               	movq	%r11, %xmm4
               	movabsq	$0x3ff0000000000000, %r11 # imm = 0x3FF0000000000000
               	movq	%r11, %xmm2
               	jmp	<addr>
               	movapd	%xmm2, %xmm5
               	vfmadd132sd	<rip>, %xmm1, %xmm5 # xmm5 = (xmm5 * mem) + xmm1
               	xorps	%xmm6, %xmm6
               	cvtsi2sd	%rax, %xmm6
               	subsd	%xmm6, %xmm5
               	xorps	%xmm6, %xmm6
               	cvtsi2sd	%rdx, %xmm6
               	vfmadd231sd	<rip>, %xmm6, %xmm5 # xmm5 = (xmm6 * mem) + xmm5
               	addsd	%xmm5, %xmm0
               	incq	%r8
               	cmpl	%edi, %r8d
               	jge	<addr>
               	movl	$0x1, %ecx
               	xorps	%xmm5, %xmm5
               	cvtsi2sd	%r8, %xmm5
               	xchgq	%rdx, %rax
               	movapd	%xmm1, %xmm15
               	movapd	%xmm4, %xmm1
               	movapd	%xmm15, %xmm4
               	movapd	%xmm2, %xmm15
               	movapd	%xmm3, %xmm2
               	movapd	%xmm15, %xmm3
               	leal	0x1(%rax), %esi
               	movslq	%esi, %rax
               	cmpl	$0x1, %ecx
               	jne	<addr>
               	addsd	%xmm5, %xmm2
               	subsd	%xmm5, %xmm1
               	leal	0x1(%rcx), %esi
               	cmpl	$0x1, %ecx
               	jne	<addr>
               	testb	$0x1, %al
               	jne	<addr>
               	movq	%rsi, %rcx
               	xchgq	%rdx, %rax
               	movapd	%xmm1, %xmm15
               	movapd	%xmm4, %xmm1
               	movapd	%xmm15, %xmm4
               	movapd	%xmm2, %xmm15
               	movapd	%xmm3, %xmm2
               	movapd	%xmm15, %xmm3
               	leal	0x1(%rax), %esi
               	movslq	%esi, %rax
               	cmpl	$0x1, %ecx
               	jne	<addr>
               	jmp	<addr>
               	retq

<main>:
               	subq	$0x18, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	movl	$0x1357, %edx           # imm = 0x1357
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movl	%edx, (%rcx,%rax,4)
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movl	%edx, 0x4(%rcx,%rax,4)
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movl	%edx, 0x8(%rcx,%rax,4)
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movl	%edx, 0xc(%rcx,%rax,4)
               	addq	$0x4, %rax
               	cmpl	$0x28, %eax
               	jl	<addr>
               	xorl	%ebx, %ebx
               	movl	$0x1, %r8d
               	leaq	-0x1(%rbx), %r12
               	xorl	%edi, %edi
               	leaq	<rip>, %rdx # <addr>
               	xorl	%r10d, %r10d
               	movl	$0x1, %r11d
               	cmpl	%ebx, %r8d
               	ja	<addr>
               	movl	$0x1, %ecx
               	movq	%r8, %rsi
               	movq	%rdx, %r9
               	testl	%ecx, %ecx
               	jne	<addr>
               	xorl	%ecx, %ecx
               	movq	%rbx, %rax
               	testq	%rcx, %rcx
               	je	<addr>
               	imulq	$0x1f, %r10, %r10
               	movl	%cs:(%r9), %ecx
               	movl	-0x4(%r9,%rsi,4), %esi
               	xorq	%rsi, %rcx
               	addq	%rcx, %r10
               	cmpq	%rax, %rdi
               	movq	%rax, %rcx
               	cmovbq	%rdi, %rcx
               	movq	%rcx, %rsi
               	shlq	$0x2, %rsi
               	addq	%rsi, %rdx
               	subq	%rcx, %rax
               	incl	%r11d
               	xorl	%esi, %esi
               	cmpq	%rax, %r8
               	ja	<addr>
               	movl	$0x1, %ecx
               	movq	%r8, %rsi
               	movq	%rdx, %r9
               	testl	%ecx, %ecx
               	jne	<addr>
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	xorl	%ebp, %ebp
               	xorl	%r14d, %r14d
               	leaq	0x4(%rdx), %r15
               	leaq	-0x1(%rax), %r13
               	testq	%rax, %rax
               	movq	%r14, %rax
               	cmovneq	%r13, %rax
               	movq	%rbp, %rdx
               	cmovneq	%r15, %rdx
               	testq	%rcx, %rcx
               	jne	<addr>
               	nop
               	jmp	<addr>
               	movq	%rsi, %r9
               	movq	%rsi, %rcx
               	jmp	<addr>
               	leaq	(%r10,%rax), %rbp
               	leaq	<rip>, %r9 # <addr>
               	xorl	%eax, %eax
               	movl	$0x1, %ecx
               	movq	%rax, %rdx
               	movq	%rbx, %rsi
               	subq	%rax, %rsi
               	cmpq	%r8, %rsi
               	jb	<addr>
               	imulq	$0x1f, %rdx, %rsi
               	movl	(%r9,%rax,4), %edx
               	leaq	(%rax,%r8), %r10
               	movl	-0x4(%r9,%r10,4), %r10d
               	xorq	%r10, %rdx
               	addq	%rsi, %rdx
               	incq	%rax
               	movq	%rbx, %rsi
               	subq	%rax, %rsi
               	cmpq	%rsi, %rdi
               	cmovbq	%rdi, %rsi
               	addq	%rsi, %rax
               	incl	%ecx
               	movq	%rbx, %rsi
               	subq	%rax, %rsi
               	cmpq	%r8, %rsi
               	jae	<addr>
               	movq	%rbx, %rsi
               	subq	%rax, %rsi
               	leaq	(%rdx,%rsi), %rax
               	cmpq	%rax, %rbp
               	jne	<addr>
               	cmpl	%ecx, %r11d
               	je	<addr>
               	nopl	(%rax)
               	jmp	<addr>
               	xorl	%ebp, %ebp
               	xorl	%eax, %eax
               	leaq	0x4(%rdx), %r14
               	testl	%ebx, %ebx
               	cmovneq	%r12, %rax
               	movq	%rbp, %rdx
               	cmovneq	%r14, %rdx
               	jmp	<addr>
               	movq	%r10, %rsi
               	movq	%r10, %rcx
               	movq	%r10, %r9
               	jmp	<addr>
               	addq	$0x2, %rdi
               	cmpl	$0x9, %edi
               	jb	<addr>
               	incq	%r8
               	cmpl	$0x7, %r8d
               	jb	<addr>
               	incq	%rbx
               	cmpl	$0x28, %ebx
               	jbe	<addr>
               	xorl	%ebx, %ebx
               	movq	%rbx, %rdi
               	callq	<addr>
               	movsd	%xmm0, 0x38(%rsp)
               	movq	%rbx, %rdi
               	callq	<addr>
               	nopw	%cs:(%rax,%rax)
               	nop
               	movsd	0x38(%rsp), %xmm14
               	ucomisd	%xmm0, %xmm14
               	jp	<addr>
               	jne	<addr>
               	incl	%ebx
               	cmpl	$0x1e, %ebx
               	jl	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movq	%rbx, %rdi
               	callq	<addr>
               	movsd	%xmm0, 0x38(%rsp)
               	movq	%rbx, %rdi
               	callq	<addr>
               	movapd	%xmm0, %xmm1
               	movsd	0x38(%rsp), %xmm0
               	movq	%rbx, %rsi
               	leaq	<rip>, %rdi
               	movb	$0x2, %al
               	callq	<addr>
               	movl	$0x2, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movq	%rbx, %rsi
               	movq	%rax, %r9
               	movq	%r8, %rdx
               	movq	%rdi, %rcx
               	movq	%rbp, %r8
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
