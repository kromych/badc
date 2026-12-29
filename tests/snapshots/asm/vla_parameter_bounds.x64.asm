
vla_parameter_bounds.x64:	file format elf64-x86-64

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

<pointer>:
               	pushq	%r15
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	movslq	%edi, %r14
               	movq	%rdx, %rbp
               	movslq	%esi, %rsi
               	movq	%rsi, %rbx
               	shlq	$0x2, %rbx
               	movq	%r14, %r15
               	imulq	%rbx, %r15
               	xorl	%r11d, %r11d
               	movq	%rsi, %r8
               	andq	$-0x8, %r8
               	movq	%r8, %rdx
               	shlq	$0x2, %rdx
               	vpxor	%xmm1, %xmm1, %xmm1
               	movq	%r11, %rax
               	cmpl	%r14d, %r11d
               	jge	<addr>
               	xorl	%ecx, %ecx
               	movq	%r11, %rdi
               	imulq	%rbx, %rdi
               	leaq	(%rbp,%rdi), %r10
               	cmpl	$0x10, %esi
               	jl	<addr>
               	movq	%r11, %rcx
               	imulq	%rbx, %rcx
               	leaq	(%rbp,%rcx), %r9
               	xorl	%ecx, %ecx
               	vmovaps	%ymm1, %ymm0
               	vpaddd	(%r9,%rcx), %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%rdx, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddd	%xmm0, %xmm2, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm2      # xmm2 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddd	%xmm2, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm2      # xmm2 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpaddd	%xmm2, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	movslq	%ecx, %rcx
               	addl	%ecx, %eax
               	movq	%r8, %rcx
               	cmpl	%esi, %ecx
               	jge	<addr>
               	addl	(%r10,%rcx,4), %eax
               	incq	%rcx
               	cmpl	%esi, %ecx
               	jl	<addr>
               	incq	%r11
               	cmpl	%r14d, %r11d
               	jl	<addr>
               	vzeroupper
               	movl	%r14d, %ecx
               	imull	%esi, %ecx
               	movslq	%ecx, %rcx
               	shlq	$0x2, %rcx
               	cmpq	%rcx, %r15
               	jne	<addr>
               	movq	%rsi, %rcx
               	shlq	$0x2, %rcx
               	cmpq	%rcx, %rbx
               	jne	<addr>
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	retq
               	movq	$-0x1, %rax
               	jmp	<addr>

<rows>:
               	movslq	%edi, %rdi
               	movslq	%ecx, %rcx
               	movslq	%esi, %rsi
               	movq	%rsi, %r9
               	shlq	$0x2, %r9
               	movq	%rdi, %rax
               	imulq	%r9, %rax
               	movl	%edi, %r8d
               	imull	%esi, %r8d
               	movslq	%r8d, %r8
               	shlq	$0x2, %r8
               	cmpq	%r8, %rax
               	jne	<addr>
               	imulq	%rax, %rcx
               	leaq	(%rdx,%rcx), %r8
               	leal	-0x1(%rdi), %ecx
               	movslq	%ecx, %rcx
               	imulq	%r9, %rcx
               	addq	%r8, %rcx
               	decl	%esi
               	movslq	%esi, %rsi
               	movl	(%rcx,%rsi,4), %ecx
               	addq	%rdx, %rax
               	subq	%rdx, %rax
               	sarq	$0x2, %rax
               	addl	%ecx, %eax
               	retq
               	movq	$-0x1, %rax
               	retq

<mixed>:
               	movslq	%edi, %rdi
               	movq	%rdi, %rax
               	shlq	$0x2, %rax
               	leaq	(%rax,%rax,2), %rdx
               	leal	(%rdi,%rdi,2), %ecx
               	movslq	%ecx, %rcx
               	shlq	$0x2, %rcx
               	cmpq	%rcx, %rdx
               	jne	<addr>
               	leaq	(%rsi,%rdx), %rcx
               	shlq	%rax
               	addq	%rcx, %rax
               	leal	-0x1(%rdi), %ecx
               	movslq	%ecx, %rcx
               	movl	(%rax,%rcx,4), %eax
               	retq
               	movq	$-0x1, %rax
               	jmp	<addr>

<unnamed>:
               	movslq	%edi, %rdi
               	movslq	%esi, %rsi
               	movq	%rsi, %rcx
               	shlq	$0x2, %rcx
               	movq	%rdi, %r8
               	imulq	%rcx, %r8
               	movl	%edi, %eax
               	imull	%esi, %eax
               	movslq	%eax, %rax
               	shlq	$0x2, %rax
               	cmpq	%rax, %r8
               	jne	<addr>
               	leal	-0x1(%rdi), %eax
               	movslq	%eax, %rax
               	imulq	%rcx, %rax
               	addq	%rdx, %rax
               	leal	-0x1(%rsi), %ecx
               	movslq	%ecx, %rcx
               	movl	(%rax,%rcx,4), %eax
               	retq
               	movq	$-0x1, %rax
               	jmp	<addr>

<main>:
               	subq	$0x68, %rsp
               	movabsq	$0x100000000, %rax      # imm = 0x100000000
               	movq	%rax, (%rsp)
               	movabsq	$0x300000002, %rax      # imm = 0x300000002
               	movq	%rax, 0x8(%rsp)
               	movabsq	$0xb0000000a, %rax      # imm = 0xB0000000A
               	movq	%rax, 0x10(%rsp)
               	movabsq	$0xd0000000c, %rax      # imm = 0xD0000000C
               	movq	%rax, 0x18(%rsp)
               	movabsq	$0x1500000014, %rax     # imm = 0x1500000014
               	movq	%rax, 0x20(%rsp)
               	movabsq	$0x1700000016, %rax     # imm = 0x1700000016
               	movq	%rax, 0x28(%rsp)
               	movabsq	$0x6500000064, %rax     # imm = 0x6500000064
               	movq	%rax, 0x30(%rsp)
               	movabsq	$0x6700000066, %rax     # imm = 0x6700000066
               	movq	%rax, 0x38(%rsp)
               	movabsq	$0x6f0000006e, %rax     # imm = 0x6F0000006E
               	movq	%rax, 0x40(%rsp)
               	movabsq	$0x7100000070, %rax     # imm = 0x7100000070
               	movq	%rax, 0x48(%rsp)
               	movabsq	$0x7900000078, %rax     # imm = 0x7900000078
               	movq	%rax, 0x50(%rsp)
               	movabsq	$0x7b0000007a, %rax     # imm = 0x7B0000007A
               	movq	%rax, 0x58(%rsp)
               	leaq	(%rsp), %rcx
               	leaq	0x30(%rcx), %rax
               	subq	%rcx, %rax
               	sarq	$0x2, %rax
               	addl	$0x7b, %eax
               	cmpl	$0x87, %eax
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x68, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x68, %rsp
               	retq
