
perf_loop_shapes.x64:	file format elf64-x86-64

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

<count_zero>:
               	movslq	%esi, %rsi
               	xorl	%eax, %eax
               	cmpl	$0x40, %esi
               	jl	<addr>
               	movq	%rsi, %rax
               	andq	$-0x20, %rax
               	xorl	%ecx, %ecx
               	vpxor	%xmm2, %xmm2, %xmm2
               	vpxor	%xmm1, %xmm1, %xmm1
               	vmovaps	%ymm1, %ymm0
               	leaq	(%rdi,%rcx), %rdx
               	vmovups	(%rdx), %ymm3
               	vpcmpeqb	%ymm2, %ymm3, %ymm3
               	vpand	<rip>, %ymm3, %ymm3
               	vpsadbw	%ymm1, %ymm3, %ymm3
               	vpaddq	%ymm3, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	vzeroupper
               	cmpl	%esi, %eax
               	jge	<addr>
               	leaq	0x1(%rcx), %rdx
               	cmpb	$0x0, (%rdi,%rax)
               	cmoveq	%rdx, %rcx
               	incq	%rax
               	cmpl	%esi, %eax
               	jl	<addr>
               	movq	%rcx, %rax
               	retq
               	movq	%rax, %rcx
               	jmp	<addr>

<partition>:
               	xorl	%eax, %eax
               	movl	$0x8, %ecx
               	cmpl	%ecx, %eax
               	jg	<addr>
               	movslq	%eax, %rdx
               	cmpl	$0x4, (%rdi,%rdx,4)
               	jge	<addr>
               	incl	%eax
               	movslq	%eax, %rdx
               	cmpl	$0x4, (%rdi,%rdx,4)
               	jl	<addr>
               	movslq	%ecx, %rsi
               	movl	(%rdi,%rsi,4), %r8d
               	cmpl	$0x4, %r8d
               	jle	<addr>
               	decl	%ecx
               	movslq	%ecx, %rsi
               	movl	(%rdi,%rsi,4), %r8d
               	cmpl	$0x4, %r8d
               	jg	<addr>
               	cmpl	%ecx, %eax
               	jg	<addr>
               	movl	(%rdi,%rdx,4), %r9d
               	movl	%r8d, (%rdi,%rdx,4)
               	movl	%r9d, (%rdi,%rsi,4)
               	incl	%eax
               	decl	%ecx
               	cmpl	%ecx, %eax
               	jle	<addr>
               	retq

<digit_power_sums>:
               	xorl	%edi, %edi
               	leaq	<rip>, %r8 # <addr>
               	movq	%rdi, %r10
               	jmp	<addr>
               	incq	%rdi
               	cmpl	$0xfa0, %edi            # imm = 0xFA0
               	jge	<addr>
               	xorl	%ecx, %ecx
               	movq	%rdi, %rax
               	testl	%eax, %eax
               	jle	<addr>
               	imulq	$0x1999999a, %rax, %rdx # imm = 0x1999999A
               	shrq	$0x20, %rdx
               	imulq	$0xa, %rdx, %r9
               	subq	%r9, %rax
               	addl	(%r8,%rax,4), %ecx
               	cmpl	%edi, %ecx
               	jg	<addr>
               	movq	%rdx, %rax
               	testl	%eax, %eax
               	jg	<addr>
               	cmpl	%edi, %ecx
               	jne	<addr>
               	incq	%r10
               	addq	%rdi, (%rsi)
               	jmp	<addr>
               	movq	%r10, %rax
               	retq

<sieve>:
               	movl	$0x2, %ecx
               	jmp	<addr>
               	incq	%rcx
               	movq	%rcx, %rax
               	imulq	%rcx, %rax
               	cmpq	$0x3e8, %rax            # imm = 0x3E8
               	jge	<addr>
               	cmpb	$0x0, (%rdi,%rcx)
               	jne	<addr>
               	nop
               	cmpl	$0x3e8, %eax            # imm = 0x3E8
               	jge	<addr>
               	movb	$0x1, (%rdi,%rax)
               	addq	%rcx, %rax
               	cmpl	$0x3e8, %eax            # imm = 0x3E8
               	jl	<addr>
               	jmp	<addr>
               	addq	$0x2, %rdi
               	movl	$0x3e6, %esi            # imm = 0x3E6
               	jmp	<addr>

<square_at>:
               	movslq	%esi, %rsi
               	movslq	(%rdi,%rsi,4), %rax
               	imulq	%rax, %rax
               	retq

<main>:
               	subq	$0x48, %rsp
               	leaq	0x8(%rsp), %rdi
               	leaq	<rip>, %rax
               	movq	(%rax), %r10
               	movq	%r10, (%rdi)
               	xorl	%esi, %esi
               	callq	<addr>
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x48, %rsp
               	retq
               	leaq	0x8(%rsp), %rdi
               	movl	$0x8, %esi
               	callq	<addr>
               	cmpq	$0x5, %rax
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x48, %rsp
               	retq
               	leaq	0x18(%rsp), %rdi
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdi)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rdi)
               	movl	0x20(%rax), %r10d
               	movl	%r10d, 0x20(%rdi)
               	xorl	%esi, %esi
               	movl	$0x8, %edx
               	movl	$0x4, %ecx
               	callq	<addr>
               	xorl	%eax, %eax
               	cmpl	$0x4, 0x18(%rsp)
               	jg	<addr>
               	movl	$0x1, %eax
               	cmpl	$0x4, 0x1c(%rsp)
               	jg	<addr>
               	movl	$0x2, %eax
               	cmpl	$0x4, 0x20(%rsp)
               	jg	<addr>
               	movl	$0x3, %eax
               	cmpl	$0x4, 0x24(%rsp)
               	jg	<addr>
               	movl	$0x4, %eax
               	cmpl	$0x4, 0x28(%rsp)
               	jg	<addr>
               	movl	$0x5, %eax
               	cmpl	$0x4, 0x2c(%rsp)
               	jg	<addr>
               	movl	$0x6, %eax
               	cmpl	$0x4, 0x30(%rsp)
               	jg	<addr>
               	movl	$0x7, %eax
               	cmpl	$0x4, 0x34(%rsp)
               	jg	<addr>
               	movl	$0x8, %eax
               	cmpl	$0x4, 0x38(%rsp)
               	jg	<addr>
               	movl	$0x9, %eax
               	jmp	<addr>
               	nopw	(%rax,%rax)
               	cmpl	$0x4, 0x18(%rsp,%rax,4)
               	jl	<addr>
               	incq	%rax
               	cmpl	$0x9, %eax
               	jl	<addr>
               	movq	$0x0, 0x10(%rsp)
               	movl	$0xfa0, %edi            # imm = 0xFA0
               	leaq	0x10(%rsp), %rsi
               	callq	<addr>
               	cmpq	$0x3, %rax
               	jne	<addr>
               	cmpq	$0xd6c, 0x10(%rsp)      # imm = 0xD6C
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x48, %rsp
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x3e8, %esi            # imm = 0x3E8
               	callq	<addr>
               	cmpq	$0xa8, %rax
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0x48, %rsp
               	retq
               	leaq	0x18(%rsp), %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	movslq	0x18(%rsp), %rcx
               	imulq	%rcx, %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	leaq	0x18(%rsp), %rdi
               	movl	$0x8, %esi
               	callq	<addr>
               	movslq	0x38(%rsp), %rcx
               	imulq	%rcx, %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0xd, %eax
               	addq	$0x48, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x48, %rsp
               	retq
               	movl	$0x3, %eax
               	addq	$0x48, %rsp
               	retq
