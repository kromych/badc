
local_array_partial_init_zero.x64:	file format elf64-x86-64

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
               	subq	$0xb8, %rsp
               	leaq	(%rsp), %rcx
               	xorl	%eax, %eax
               	vpbroadcastd	<rip>, %ymm0
               	leaq	(%rcx,%rax), %rdx
               	vmovups	%ymm0, (%rdx)
               	addq	$0x20, %rax
               	cmpq	$0xa0, %rax
               	jne	<addr>
               	vzeroupper
               	leaq	%cs:(%rsp), %rdi
               	movl	(%rsp), %eax
               	addl	0x9c(%rsp), %eax
               	movl	%eax, 0xa0(%rsp)
               	movl	0xa0(%rsp), %eax
               	leaq	0x38(%rsp), %rsi
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rsi)
               	vmovups	%ymm14, 0x20(%rsi)
               	vmovups	%ymm14, 0x40(%rsi)
               	movl	$0x0, 0x60(%rsi)
               	vzeroupper
               	movl	$0x18, %eax
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	vpaddd	(%rsi,%rcx), %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	$0x60, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %edx
               	movslq	%edx, %rdx
               	vzeroupper
               	addl	0x38(%rsp,%rax,4), %edx
               	incq	%rax
               	cmpl	$0x19, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	vpbroadcastd	<rip>, %ymm0
               	leaq	(%rdi,%rax), %rcx
               	vmovups	%ymm0, (%rcx)
               	addq	$0x20, %rax
               	cmpq	$0xa0, %rax
               	jne	<addr>
               	vzeroupper
               	movl	(%rsp), %eax
               	addl	0x9c(%rsp), %eax
               	movl	%eax, 0xa8(%rsp)
               	movl	0xa8(%rsp), %eax
               	leaq	0x38(%rsp), %rsi
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rsi)
               	vmovups	%ymm14, 0x20(%rsi)
               	vmovups	%ymm14, 0x40(%rsi)
               	movl	$0x0, 0x60(%rsi)
               	vzeroupper
               	movl	$0x18, %eax
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	vpaddd	(%rsi,%rcx), %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	$0x60, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	movslq	%ecx, %rcx
               	vzeroupper
               	addl	0x38(%rsp,%rax,4), %ecx
               	incq	%rax
               	cmpl	$0x19, %eax
               	jl	<addr>
               	testl	%edx, %edx
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0xb8, %rsp
               	retq
               	testl	%ecx, %ecx
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0xb8, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0xb8, %rsp
               	retq
