
inline_recursive_frame_bound.x64:	file format elf64-x86-64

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

<rec>:
               	subq	$0x118, %rsp            # imm = 0x118
               	leaq	%cs:0x10(%rsp), %rcx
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
               	vmovd	%esi, %xmm1
               	vpbroadcastd	%xmm1, %ymm1
               	vpaddd	%ymm0, %ymm1, %ymm2
               	vpmulld	<rip>, %ymm2, %ymm2
               	vpaddd	<rip>, %ymm2, %ymm2
               	leaq	(%rcx,%rax), %rdx
               	vmovups	%ymm2, (%rdx)
               	vpaddd	<rip>, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	$0x100, %rax            # imm = 0x100
               	jne	<addr>
               	vzeroupper
               	leaq	%cs:0x10(%rsp), %rcx
               	xorl	%eax, %eax
               	vpxor	%xmm0, %xmm0, %xmm0
               	vpaddd	(%rcx,%rax), %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	$0x100, %rax            # imm = 0x100
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vzeroupper
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	movslq	%ecx, %rcx
               	movl	%ecx, (%rdi)
               	testl	%esi, %esi
               	jg	<addr>
               	movq	%rcx, %rax
               	addq	$0x118, %rsp            # imm = 0x118
               	retq
               	decl	%esi
               	movq	%rcx, 0x8(%rsp)
               	callq	<addr>
               	movq	0x8(%rsp), %rcx
               	addl	%ecx, %eax
               	addq	$0x118, %rsp            # imm = 0x118
               	retq

<once>:
               	leal	(%rdi,%rdi,2), %eax
               	incl	%eax
               	addl	$0x7, %eax
               	retq

<main>:
               	subq	$0x18, %rsp
               	xorl	%esi, %esi
               	movl	%esi, 0x8(%rsp)
               	leaq	0x8(%rsp), %rdi
               	callq	<addr>
               	cmpl	$0x17e0, %eax           # imm = 0x17E0
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	0x8(%rsp), %eax
               	cmpl	$0x17e0, %eax           # imm = 0x17E0
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x18, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x18, %rsp
               	retq
