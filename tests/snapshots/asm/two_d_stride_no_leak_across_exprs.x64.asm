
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
               	movl	$0x100, %ecx            # imm = 0x100
               	leaq	(%rsp), %rdx
               	xorl	%eax, %eax
               	movabsq	$0x100000000, %r11      # imm = 0x100000000
               	vmovq	%r11, %xmm0
               	vpbroadcastq	%xmm0, %ymm0
               	movabsq	$0x300000002, %rsi      # imm = 0x300000002
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %rsi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movabsq	$0x500000004, %rsi      # imm = 0x500000004
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %rsi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movabsq	$0x700000006, %rsi      # imm = 0x700000006
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %rsi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x8, %r11d
               	vmovd	%r11d, %xmm1
               	vpbroadcastd	%xmm1, %ymm1
               	vmovss	<rip>, %xmm2
               	vbroadcastss	%xmm2, %ymm2
               	vmovdqa	%xmm0, %xmm3
               	vextracti128	$0x1, %ymm0, %xmm4
               	vcvtdq2ps	%xmm3, %xmm3
               	vcvtdq2ps	%xmm4, %xmm4
               	vmovdqa	%xmm3, %xmm3
               	vinserti128	$0x1, %xmm4, %ymm3, %ymm3
               	vmulps	%ymm2, %ymm3, %ymm3
               	leaq	(%rdx,%rax), %rsi
               	vmovups	%ymm3, (%rsi)
               	vpaddd	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	%rcx, %rax
               	jne	<addr>
               	movss	0x20(%rsp), %xmm0
               	ucomiss	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x2, %eax
               	vzeroupper
               	addq	$0x108, %rsp            # imm = 0x108
               	retq
               	vmovss	<rip>, %xmm0
               	movss	%xmm0, (%rsp)
               	movss	(%rsp), %xmm1
               	ucomiss	%xmm0, %xmm1
               	jp	<addr>
               	je	<addr>
               	movl	$0x3, %eax
               	vzeroupper
               	addq	$0x108, %rsp            # imm = 0x108
               	retq
               	xorl	%eax, %eax
               	vzeroupper
               	addq	$0x108, %rsp            # imm = 0x108
               	retq
