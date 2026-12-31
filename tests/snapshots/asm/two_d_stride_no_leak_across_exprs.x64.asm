
two_d_stride_no_leak_across_exprs.x64:	file format elf64-x86-64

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
               	subq	$0x108, %rsp            # imm = 0x108
               	leaq	(%rsp), %rcx
               	xorl	%eax, %eax
               	vpbroadcastq	<rip>, %ymm0
               	movabsq	$0x300000002, %rdx      # imm = 0x300000002
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %rdx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movabsq	$0x500000004, %rdx      # imm = 0x500000004
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %rdx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movabsq	$0x700000006, %rdx      # imm = 0x700000006
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %rdx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	vmovss	<rip>, %xmm1
               	vbroadcastss	%xmm1, %ymm1
               	vcvtdq2ps	%ymm0, %ymm2
               	vmulps	%ymm1, %ymm2, %ymm2
               	leaq	(%rcx,%rax), %rdx
               	vmovups	%ymm2, (%rdx)
               	vpaddd	<rip>, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	$0x100, %rax            # imm = 0x100
               	jne	<addr>
               	vzeroupper
               	vmovss	0x20(%rsp), %xmm0
               	vucomiss	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x108, %rsp            # imm = 0x108
               	retq
               	vmovss	<rip>, %xmm0
               	vmovss	%xmm0, (%rsp)
               	vmovss	(%rsp), %xmm1
               	vucomiss	%xmm0, %xmm1
               	jp	<addr>
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x108, %rsp            # imm = 0x108
               	retq
               	xorl	%eax, %eax
               	addq	$0x108, %rsp            # imm = 0x108
               	retq
