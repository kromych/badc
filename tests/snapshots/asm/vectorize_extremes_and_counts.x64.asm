
vectorize_extremes_and_counts.x64:	file format elf64-x86-64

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

<largest_i8>:
               	movslq	%edi, %rdi
               	movsbq	%dl, %rdx
               	xorl	%eax, %eax
               	cmpl	$0x40, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x20, %rax
               	xorl	%ecx, %ecx
               	vpbroadcastd	<rip>, %ymm0 # <addr>
               	leaq	(%rsi,%rcx), %r8
               	vmovups	(%r8), %ymm1
               	vpmaxsb	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpmaxsb	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpmaxsb	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpmaxsb	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x2, %xmm0, %xmm1      # xmm1 = xmm0[2,3,4,5,6,7,8,9,10,11,12,13,14,15],zero,zero
               	vpmaxsb	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x1, %xmm0, %xmm1      # xmm1 = xmm0[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15],zero
               	vpmaxsb	%xmm1, %xmm0, %xmm0
               	vpextrb	$0x0, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	cmpl	%edx, %ecx
               	cmovgq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movsbq	(%rsi,%rax), %rcx
               	cmpl	%edx, %ecx
               	cmovgq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<largest_i8_ref>:
               	subq	$0x18, %rsp
               	movsbq	%dl, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movsbq	(%rsi,%rax), %rax
               	cmpl	%edx, %eax
               	cmovgq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<smallest_i8>:
               	movslq	%edi, %rdi
               	movsbq	%dl, %rdx
               	xorl	%eax, %eax
               	cmpl	$0x40, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x20, %rax
               	xorl	%ecx, %ecx
               	vpbroadcastd	<rip>, %ymm0 # <addr>
               	leaq	(%rsi,%rcx), %r8
               	vmovups	(%r8), %ymm1
               	vpminsb	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpminsb	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpminsb	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpminsb	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x2, %xmm0, %xmm1      # xmm1 = xmm0[2,3,4,5,6,7,8,9,10,11,12,13,14,15],zero,zero
               	vpminsb	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x1, %xmm0, %xmm1      # xmm1 = xmm0[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15],zero
               	vpminsb	%xmm1, %xmm0, %xmm0
               	vpextrb	$0x0, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	cmpl	%edx, %ecx
               	cmovlq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movsbq	(%rsi,%rax), %rcx
               	cmpl	%edx, %ecx
               	cmovlq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<smallest_i8_ref>:
               	subq	$0x18, %rsp
               	movsbq	%dl, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movsbq	(%rsi,%rax), %rax
               	cmpl	%edx, %eax
               	cmovlq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<last_largest_i8>:
               	movslq	%edi, %rdi
               	movsbq	%dl, %rdx
               	xorl	%eax, %eax
               	cmpl	$0x40, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x20, %rax
               	xorl	%ecx, %ecx
               	vpbroadcastd	<rip>, %ymm0 # <addr>
               	leaq	(%rsi,%rcx), %r8
               	vmovups	(%r8), %ymm1
               	vpmaxsb	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpmaxsb	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpmaxsb	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpmaxsb	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x2, %xmm0, %xmm1      # xmm1 = xmm0[2,3,4,5,6,7,8,9,10,11,12,13,14,15],zero,zero
               	vpmaxsb	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x1, %xmm0, %xmm1      # xmm1 = xmm0[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15],zero
               	vpmaxsb	%xmm1, %xmm0, %xmm0
               	vpextrb	$0x0, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	cmpl	%ecx, %edx
               	cmovleq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movsbq	(%rsi,%rax), %rcx
               	cmpl	%ecx, %edx
               	cmovleq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<last_largest_i8_ref>:
               	subq	$0x18, %rsp
               	movsbq	%dl, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movsbq	(%rsi,%rax), %rax
               	cmpl	%eax, %edx
               	cmovleq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<chosen_smallest_i8>:
               	movslq	%edi, %rdi
               	movsbq	%dl, %rdx
               	xorl	%eax, %eax
               	cmpl	$0x40, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x20, %rax
               	xorl	%ecx, %ecx
               	vpbroadcastd	<rip>, %ymm0 # <addr>
               	leaq	(%rsi,%rcx), %r8
               	vmovups	(%r8), %ymm1
               	vpminsb	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpminsb	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpminsb	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpminsb	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x2, %xmm0, %xmm1      # xmm1 = xmm0[2,3,4,5,6,7,8,9,10,11,12,13,14,15],zero,zero
               	vpminsb	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x1, %xmm0, %xmm1      # xmm1 = xmm0[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15],zero
               	vpminsb	%xmm1, %xmm0, %xmm0
               	vpextrb	$0x0, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	cmpl	%edx, %ecx
               	cmovlq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movsbq	(%rsi,%rax), %rcx
               	cmpl	%edx, %ecx
               	cmovlq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<chosen_smallest_i8_ref>:
               	subq	$0x18, %rsp
               	movsbq	%dl, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movsbq	(%rsi,%rax), %rax
               	cmpl	%edx, %eax
               	cmovlq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<largest_u8>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x40, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x20, %rax
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r8
               	vmovups	(%r8), %ymm1
               	vpmaxub	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpmaxub	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpmaxub	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpmaxub	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x2, %xmm0, %xmm1      # xmm1 = xmm0[2,3,4,5,6,7,8,9,10,11,12,13,14,15],zero,zero
               	vpmaxub	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x1, %xmm0, %xmm1      # xmm1 = xmm0[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15],zero
               	vpmaxub	%xmm1, %xmm0, %xmm0
               	vpextrb	$0x0, %xmm0, %ecx
               	movl	%edx, %r8d
               	andl	$0xff, %r8d
               	cmpl	%r8d, %ecx
               	cmovgq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movzbq	(%rsi,%rax), %rcx
               	movl	%edx, %r8d
               	andl	$0xff, %r8d
               	cmpl	%r8d, %ecx
               	cmovgq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	andl	$0xff, %edx
               	movq	%rdx, %rax
               	retq

<largest_u8_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movzbq	(%rsi,%rax), %rax
               	movl	%edx, %ecx
               	andl	$0xff, %ecx
               	cmpl	%ecx, %eax
               	cmovgq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	andl	$0xff, %edx
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<smallest_u8>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x40, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x20, %rax
               	xorl	%ecx, %ecx
               	vpcmpeqd	%ymm0, %ymm0, %ymm0
               	leaq	(%rsi,%rcx), %r8
               	vmovups	(%r8), %ymm1
               	vpminub	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpminub	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpminub	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpminub	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x2, %xmm0, %xmm1      # xmm1 = xmm0[2,3,4,5,6,7,8,9,10,11,12,13,14,15],zero,zero
               	vpminub	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x1, %xmm0, %xmm1      # xmm1 = xmm0[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15],zero
               	vpminub	%xmm1, %xmm0, %xmm0
               	vpextrb	$0x0, %xmm0, %ecx
               	movl	%edx, %r8d
               	andl	$0xff, %r8d
               	cmpl	%r8d, %ecx
               	cmovlq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movzbq	(%rsi,%rax), %rcx
               	movl	%edx, %r8d
               	andl	$0xff, %r8d
               	cmpl	%r8d, %ecx
               	cmovlq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	andl	$0xff, %edx
               	movq	%rdx, %rax
               	retq

<smallest_u8_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movzbq	(%rsi,%rax), %rax
               	movl	%edx, %ecx
               	andl	$0xff, %ecx
               	cmpl	%ecx, %eax
               	cmovlq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	andl	$0xff, %edx
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<last_largest_u8>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x40, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x20, %rax
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r8
               	vmovups	(%r8), %ymm1
               	vpmaxub	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpmaxub	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpmaxub	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpmaxub	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x2, %xmm0, %xmm1      # xmm1 = xmm0[2,3,4,5,6,7,8,9,10,11,12,13,14,15],zero,zero
               	vpmaxub	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x1, %xmm0, %xmm1      # xmm1 = xmm0[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15],zero
               	vpmaxub	%xmm1, %xmm0, %xmm0
               	vpextrb	$0x0, %xmm0, %ecx
               	movl	%edx, %r8d
               	andl	$0xff, %r8d
               	cmpl	%ecx, %r8d
               	cmovleq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movl	%edx, %r8d
               	andl	$0xff, %r8d
               	movzbq	(%rsi,%rax), %rcx
               	cmpl	%ecx, %r8d
               	cmovleq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	andl	$0xff, %edx
               	movq	%rdx, %rax
               	retq

<last_largest_u8_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movl	%edx, %ecx
               	andl	$0xff, %ecx
               	movzbq	(%rsi,%rax), %rax
               	cmpl	%eax, %ecx
               	cmovleq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	andl	$0xff, %edx
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<chosen_smallest_u8>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x40, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x20, %rax
               	xorl	%ecx, %ecx
               	vpcmpeqd	%ymm0, %ymm0, %ymm0
               	leaq	(%rsi,%rcx), %r8
               	vmovups	(%r8), %ymm1
               	vpminub	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpminub	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpminub	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpminub	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x2, %xmm0, %xmm1      # xmm1 = xmm0[2,3,4,5,6,7,8,9,10,11,12,13,14,15],zero,zero
               	vpminub	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x1, %xmm0, %xmm1      # xmm1 = xmm0[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15],zero
               	vpminub	%xmm1, %xmm0, %xmm0
               	vpextrb	$0x0, %xmm0, %ecx
               	andq	$0xff, %rdx
               	cmpl	%edx, %ecx
               	cmovlq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movzbq	(%rsi,%rax), %rcx
               	andq	$0xff, %rdx
               	cmpl	%edx, %ecx
               	cmovlq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	andl	$0xff, %edx
               	movq	%rdx, %rax
               	retq

<chosen_smallest_u8_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movzbq	(%rsi,%rax), %rax
               	andq	$0xff, %rdx
               	cmpl	%edx, %eax
               	cmovlq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	andl	$0xff, %edx
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<largest_i16>:
               	movslq	%edi, %rdi
               	movswq	%dx, %rdx
               	xorl	%eax, %eax
               	cmpl	$0x20, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x10, %rax
               	movq	%rax, %r8
               	shlq	%r8
               	xorl	%ecx, %ecx
               	vpbroadcastd	<rip>, %ymm0 # <addr>
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm1
               	vpmaxsw	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpmaxsw	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpmaxsw	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpmaxsw	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x2, %xmm0, %xmm1      # xmm1 = xmm0[2,3,4,5,6,7,8,9,10,11,12,13,14,15],zero,zero
               	vpmaxsw	%xmm1, %xmm0, %xmm0
               	vpextrw	$0x0, %xmm0, %ecx
               	movswq	%cx, %rcx
               	cmpl	%edx, %ecx
               	cmovgq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movswq	(%rsi,%rax,2), %rcx
               	cmpl	%edx, %ecx
               	cmovgq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<largest_i16_ref>:
               	subq	$0x18, %rsp
               	movswq	%dx, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movswq	(%rsi,%rax,2), %rax
               	cmpl	%edx, %eax
               	cmovgq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<smallest_i16>:
               	movslq	%edi, %rdi
               	movswq	%dx, %rdx
               	xorl	%eax, %eax
               	cmpl	$0x20, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x10, %rax
               	movq	%rax, %r8
               	shlq	%r8
               	xorl	%ecx, %ecx
               	vpbroadcastd	<rip>, %ymm0 # <addr>
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm1
               	vpminsw	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpminsw	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpminsw	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpminsw	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x2, %xmm0, %xmm1      # xmm1 = xmm0[2,3,4,5,6,7,8,9,10,11,12,13,14,15],zero,zero
               	vpminsw	%xmm1, %xmm0, %xmm0
               	vpextrw	$0x0, %xmm0, %ecx
               	movswq	%cx, %rcx
               	cmpl	%edx, %ecx
               	cmovlq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movswq	(%rsi,%rax,2), %rcx
               	cmpl	%edx, %ecx
               	cmovlq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<smallest_i16_ref>:
               	subq	$0x18, %rsp
               	movswq	%dx, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movswq	(%rsi,%rax,2), %rax
               	cmpl	%edx, %eax
               	cmovlq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<last_largest_i16>:
               	movslq	%edi, %rdi
               	movswq	%dx, %rdx
               	xorl	%eax, %eax
               	cmpl	$0x20, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x10, %rax
               	movq	%rax, %r8
               	shlq	%r8
               	xorl	%ecx, %ecx
               	vpbroadcastd	<rip>, %ymm0 # <addr>
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm1
               	vpmaxsw	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpmaxsw	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpmaxsw	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpmaxsw	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x2, %xmm0, %xmm1      # xmm1 = xmm0[2,3,4,5,6,7,8,9,10,11,12,13,14,15],zero,zero
               	vpmaxsw	%xmm1, %xmm0, %xmm0
               	vpextrw	$0x0, %xmm0, %ecx
               	movswq	%cx, %rcx
               	cmpl	%ecx, %edx
               	cmovleq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movswq	(%rsi,%rax,2), %rcx
               	cmpl	%ecx, %edx
               	cmovleq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<last_largest_i16_ref>:
               	subq	$0x18, %rsp
               	movswq	%dx, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movswq	(%rsi,%rax,2), %rax
               	cmpl	%eax, %edx
               	cmovleq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<chosen_smallest_i16>:
               	movslq	%edi, %rdi
               	movswq	%dx, %rdx
               	xorl	%eax, %eax
               	cmpl	$0x20, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x10, %rax
               	movq	%rax, %r8
               	shlq	%r8
               	xorl	%ecx, %ecx
               	vpbroadcastd	<rip>, %ymm0 # <addr>
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm1
               	vpminsw	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpminsw	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpminsw	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpminsw	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x2, %xmm0, %xmm1      # xmm1 = xmm0[2,3,4,5,6,7,8,9,10,11,12,13,14,15],zero,zero
               	vpminsw	%xmm1, %xmm0, %xmm0
               	vpextrw	$0x0, %xmm0, %ecx
               	movswq	%cx, %rcx
               	cmpl	%edx, %ecx
               	cmovlq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movswq	(%rsi,%rax,2), %rcx
               	cmpl	%edx, %ecx
               	cmovlq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<chosen_smallest_i16_ref>:
               	subq	$0x18, %rsp
               	movswq	%dx, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movswq	(%rsi,%rax,2), %rax
               	cmpl	%edx, %eax
               	cmovlq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<largest_u16>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x20, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x10, %rax
               	movq	%rax, %r8
               	shlq	%r8
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm1
               	vpmaxuw	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpmaxuw	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpmaxuw	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpmaxuw	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x2, %xmm0, %xmm1      # xmm1 = xmm0[2,3,4,5,6,7,8,9,10,11,12,13,14,15],zero,zero
               	vpmaxuw	%xmm1, %xmm0, %xmm0
               	vpextrw	$0x0, %xmm0, %ecx
               	movl	%edx, %r8d
               	andl	$0xffff, %r8d           # imm = 0xFFFF
               	cmpl	%r8d, %ecx
               	cmovgq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movzwq	(%rsi,%rax,2), %rcx
               	movl	%edx, %r8d
               	andl	$0xffff, %r8d           # imm = 0xFFFF
               	cmpl	%r8d, %ecx
               	cmovgq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	movq	%rdx, %rax
               	retq

<largest_u16_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movzwq	(%rsi,%rax,2), %rax
               	movl	%edx, %ecx
               	andl	$0xffff, %ecx           # imm = 0xFFFF
               	cmpl	%ecx, %eax
               	cmovgq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<smallest_u16>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x20, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x10, %rax
               	movq	%rax, %r8
               	shlq	%r8
               	xorl	%ecx, %ecx
               	vpcmpeqd	%ymm0, %ymm0, %ymm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm1
               	vpminuw	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpminuw	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpminuw	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpminuw	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x2, %xmm0, %xmm1      # xmm1 = xmm0[2,3,4,5,6,7,8,9,10,11,12,13,14,15],zero,zero
               	vpminuw	%xmm1, %xmm0, %xmm0
               	vpextrw	$0x0, %xmm0, %ecx
               	movl	%edx, %r8d
               	andl	$0xffff, %r8d           # imm = 0xFFFF
               	cmpl	%r8d, %ecx
               	cmovlq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movzwq	(%rsi,%rax,2), %rcx
               	movl	%edx, %r8d
               	andl	$0xffff, %r8d           # imm = 0xFFFF
               	cmpl	%r8d, %ecx
               	cmovlq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	movq	%rdx, %rax
               	retq

<smallest_u16_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movzwq	(%rsi,%rax,2), %rax
               	movl	%edx, %ecx
               	andl	$0xffff, %ecx           # imm = 0xFFFF
               	cmpl	%ecx, %eax
               	cmovlq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<last_largest_u16>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x20, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x10, %rax
               	movq	%rax, %r8
               	shlq	%r8
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm1
               	vpmaxuw	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpmaxuw	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpmaxuw	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpmaxuw	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x2, %xmm0, %xmm1      # xmm1 = xmm0[2,3,4,5,6,7,8,9,10,11,12,13,14,15],zero,zero
               	vpmaxuw	%xmm1, %xmm0, %xmm0
               	vpextrw	$0x0, %xmm0, %ecx
               	movl	%edx, %r8d
               	andl	$0xffff, %r8d           # imm = 0xFFFF
               	cmpl	%ecx, %r8d
               	cmovleq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movl	%edx, %r8d
               	andl	$0xffff, %r8d           # imm = 0xFFFF
               	movzwq	(%rsi,%rax,2), %rcx
               	cmpl	%ecx, %r8d
               	cmovleq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	movq	%rdx, %rax
               	retq

<last_largest_u16_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movl	%edx, %ecx
               	andl	$0xffff, %ecx           # imm = 0xFFFF
               	movzwq	(%rsi,%rax,2), %rax
               	cmpl	%eax, %ecx
               	cmovleq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<chosen_smallest_u16>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x20, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x10, %rax
               	movq	%rax, %r8
               	shlq	%r8
               	xorl	%ecx, %ecx
               	vpcmpeqd	%ymm0, %ymm0, %ymm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm1
               	vpminuw	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpminuw	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpminuw	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpminuw	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x2, %xmm0, %xmm1      # xmm1 = xmm0[2,3,4,5,6,7,8,9,10,11,12,13,14,15],zero,zero
               	vpminuw	%xmm1, %xmm0, %xmm0
               	vpextrw	$0x0, %xmm0, %ecx
               	andq	$0xffff, %rdx           # imm = 0xFFFF
               	cmpl	%edx, %ecx
               	cmovlq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movzwq	(%rsi,%rax,2), %rcx
               	andq	$0xffff, %rdx           # imm = 0xFFFF
               	cmpl	%edx, %ecx
               	cmovlq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	movq	%rdx, %rax
               	retq

<chosen_smallest_u16_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movzwq	(%rsi,%rax,2), %rax
               	andq	$0xffff, %rdx           # imm = 0xFFFF
               	cmpl	%edx, %eax
               	cmovlq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<largest_i32>:
               	movslq	%edi, %rdi
               	movslq	%edx, %rdx
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	vpbroadcastd	<rip>, %ymm0 # <addr>
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm1
               	vpmaxsd	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpmaxsd	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpmaxsd	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpmaxsd	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	movslq	%ecx, %rcx
               	cmpl	%edx, %ecx
               	cmovgq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	(%rsi,%rax,4), %rcx
               	cmpl	%edx, %ecx
               	cmovgq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<largest_i32_ref>:
               	subq	$0x18, %rsp
               	movslq	%edx, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movslq	(%rsi,%rax,4), %rax
               	cmpl	%edx, %eax
               	cmovgq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<smallest_i32>:
               	movslq	%edi, %rdi
               	movslq	%edx, %rdx
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	vpbroadcastd	<rip>, %ymm0 # <addr>
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm1
               	vpminsd	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpminsd	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpminsd	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpminsd	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	movslq	%ecx, %rcx
               	cmpl	%edx, %ecx
               	cmovlq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	(%rsi,%rax,4), %rcx
               	cmpl	%edx, %ecx
               	cmovlq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<smallest_i32_ref>:
               	subq	$0x18, %rsp
               	movslq	%edx, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movslq	(%rsi,%rax,4), %rax
               	cmpl	%edx, %eax
               	cmovlq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<last_largest_i32>:
               	movslq	%edi, %rdi
               	movslq	%edx, %rdx
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	vpbroadcastd	<rip>, %ymm0 # <addr>
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm1
               	vpmaxsd	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpmaxsd	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpmaxsd	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpmaxsd	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	movslq	%ecx, %rcx
               	cmpl	%ecx, %edx
               	cmovleq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	(%rsi,%rax,4), %rcx
               	cmpl	%ecx, %edx
               	cmovleq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<last_largest_i32_ref>:
               	subq	$0x18, %rsp
               	movslq	%edx, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movslq	(%rsi,%rax,4), %rax
               	cmpl	%eax, %edx
               	cmovleq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<chosen_smallest_i32>:
               	movslq	%edi, %rdi
               	movslq	%edx, %rdx
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	vpbroadcastd	<rip>, %ymm0 # <addr>
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm1
               	vpminsd	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpminsd	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpminsd	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpminsd	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	movslq	%ecx, %rcx
               	cmpl	%edx, %ecx
               	cmovlq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	(%rsi,%rax,4), %rcx
               	cmpl	%edx, %ecx
               	cmovlq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<chosen_smallest_i32_ref>:
               	subq	$0x18, %rsp
               	movslq	%edx, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movslq	(%rsi,%rax,4), %rax
               	cmpl	%edx, %eax
               	cmovlq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<largest_u32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm1
               	vpmaxud	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpmaxud	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpmaxud	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpmaxud	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	cmpl	%edx, %ecx
               	cmovaq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movl	(%rsi,%rax,4), %ecx
               	cmpl	%edx, %ecx
               	cmovaq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<largest_u32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movl	(%rsi,%rax,4), %eax
               	cmpl	%edx, %eax
               	cmovaq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<smallest_u32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	vpcmpeqd	%ymm0, %ymm0, %ymm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm1
               	vpminud	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpminud	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpminud	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpminud	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	cmpl	%edx, %ecx
               	cmovbq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movl	(%rsi,%rax,4), %ecx
               	cmpl	%edx, %ecx
               	cmovbq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<smallest_u32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movl	(%rsi,%rax,4), %eax
               	cmpl	%edx, %eax
               	cmovbq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<last_largest_u32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm1
               	vpmaxud	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpmaxud	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpmaxud	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpmaxud	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	cmpl	%ecx, %edx
               	cmovbeq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movl	(%rsi,%rax,4), %ecx
               	cmpl	%ecx, %edx
               	cmovbeq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<last_largest_u32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movl	(%rsi,%rax,4), %eax
               	cmpl	%eax, %edx
               	cmovbeq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<chosen_smallest_u32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	vpcmpeqd	%ymm0, %ymm0, %ymm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm1
               	vpminud	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpminud	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpminud	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpminud	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	cmpl	%edx, %ecx
               	cmovbq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movl	(%rsi,%rax,4), %ecx
               	cmpl	%edx, %ecx
               	cmovbq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<chosen_smallest_u32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movl	(%rsi,%rax,4), %eax
               	cmpl	%edx, %eax
               	cmovbq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<largest_i64>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	xorl	%ecx, %ecx
               	vpbroadcastq	<rip>, %ymm0 # <addr>
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm1
               	vpcmpgtq	%ymm1, %ymm0, %ymm2
               	vpblendvb	%ymm2, %ymm0, %ymm1, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpcmpgtq	%xmm0, %xmm1, %xmm2
               	vpblendvb	%xmm2, %xmm1, %xmm0, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpcmpgtq	%xmm1, %xmm0, %xmm2
               	vpblendvb	%xmm2, %xmm0, %xmm1, %xmm0
               	vmovq	%xmm0, %rcx
               	cmpq	%rdx, %rcx
               	cmovgq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movq	(%rsi,%rax,8), %rcx
               	cmpq	%rdx, %rcx
               	cmovgq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<largest_i64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movq	(%rsi,%rax,8), %rax
               	cmpq	%rdx, %rax
               	cmovgq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<smallest_i64>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	xorl	%ecx, %ecx
               	vpbroadcastq	<rip>, %ymm0 # <addr>
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm1
               	vpcmpgtq	%ymm1, %ymm0, %ymm2
               	vpblendvb	%ymm2, %ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpcmpgtq	%xmm0, %xmm1, %xmm2
               	vpblendvb	%xmm2, %xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpcmpgtq	%xmm1, %xmm0, %xmm2
               	vpblendvb	%xmm2, %xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	cmpq	%rdx, %rcx
               	cmovlq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movq	(%rsi,%rax,8), %rcx
               	cmpq	%rdx, %rcx
               	cmovlq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<smallest_i64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movq	(%rsi,%rax,8), %rax
               	cmpq	%rdx, %rax
               	cmovlq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<last_largest_i64>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	xorl	%ecx, %ecx
               	vpbroadcastq	<rip>, %ymm0 # <addr>
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm1
               	vpcmpgtq	%ymm1, %ymm0, %ymm2
               	vpblendvb	%ymm2, %ymm0, %ymm1, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpcmpgtq	%xmm0, %xmm1, %xmm2
               	vpblendvb	%xmm2, %xmm1, %xmm0, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpcmpgtq	%xmm1, %xmm0, %xmm2
               	vpblendvb	%xmm2, %xmm0, %xmm1, %xmm0
               	vmovq	%xmm0, %rcx
               	cmpq	%rcx, %rdx
               	cmovleq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movq	(%rsi,%rax,8), %rcx
               	cmpq	%rcx, %rdx
               	cmovleq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<last_largest_i64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movq	(%rsi,%rax,8), %rax
               	cmpq	%rax, %rdx
               	cmovleq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<chosen_smallest_i64>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	xorl	%ecx, %ecx
               	vpbroadcastq	<rip>, %ymm0 # <addr>
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm1
               	vpcmpgtq	%ymm1, %ymm0, %ymm2
               	vpblendvb	%ymm2, %ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpcmpgtq	%xmm0, %xmm1, %xmm2
               	vpblendvb	%xmm2, %xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpcmpgtq	%xmm1, %xmm0, %xmm2
               	vpblendvb	%xmm2, %xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	cmpq	%rdx, %rcx
               	cmovlq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movq	(%rsi,%rax,8), %rcx
               	cmpq	%rdx, %rcx
               	cmovlq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<chosen_smallest_i64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movq	(%rsi,%rax,8), %rax
               	cmpq	%rdx, %rax
               	cmovlq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<largest_u64>:
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movq	(%rsi,%rax,8), %rcx
               	cmpq	%rdx, %rcx
               	cmovaq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<largest_u64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movq	(%rsi,%rax,8), %rax
               	cmpq	%rdx, %rax
               	cmovaq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<smallest_u64>:
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movq	(%rsi,%rax,8), %rcx
               	cmpq	%rdx, %rcx
               	cmovbq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<smallest_u64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movq	(%rsi,%rax,8), %rax
               	cmpq	%rdx, %rax
               	cmovbq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<last_largest_u64>:
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movq	(%rsi,%rax,8), %rcx
               	cmpq	%rcx, %rdx
               	cmovbeq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<last_largest_u64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movq	(%rsi,%rax,8), %rax
               	cmpq	%rax, %rdx
               	cmovbeq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<chosen_smallest_u64>:
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movq	(%rsi,%rax,8), %rcx
               	cmpq	%rdx, %rcx
               	cmovbq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<chosen_smallest_u64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movq	(%rsi,%rax,8), %rax
               	cmpq	%rdx, %rax
               	cmovbq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<largest_i32_of_i16>:
               	movslq	%edi, %rdi
               	movslq	%edx, %rdx
               	xorl	%eax, %eax
               	cmpl	$0x20, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x10, %rax
               	movq	%rax, %r8
               	shlq	%r8
               	xorl	%ecx, %ecx
               	vpbroadcastd	<rip>, %ymm0 # <addr>
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm1
               	vpmaxsw	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpmaxsw	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpmaxsw	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpmaxsw	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x2, %xmm0, %xmm1      # xmm1 = xmm0[2,3,4,5,6,7,8,9,10,11,12,13,14,15],zero,zero
               	vpmaxsw	%xmm1, %xmm0, %xmm0
               	vpextrw	$0x0, %xmm0, %ecx
               	movswq	%cx, %rcx
               	cmpl	%edx, %ecx
               	cmovgq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movswq	(%rsi,%rax,2), %rcx
               	cmpl	%edx, %ecx
               	cmovgq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<largest_i32_of_i16_ref>:
               	subq	$0x18, %rsp
               	movslq	%edx, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movswq	(%rsi,%rax,2), %rax
               	cmpl	%edx, %eax
               	cmovgq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<smallest_i32_of_u8>:
               	movslq	%edi, %rdi
               	movslq	%edx, %rdx
               	xorl	%eax, %eax
               	cmpl	$0x40, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x20, %rax
               	xorl	%ecx, %ecx
               	vpcmpeqd	%ymm0, %ymm0, %ymm0
               	leaq	(%rsi,%rcx), %r8
               	vmovups	(%r8), %ymm1
               	vpminub	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpminub	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpminub	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpminub	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x2, %xmm0, %xmm1      # xmm1 = xmm0[2,3,4,5,6,7,8,9,10,11,12,13,14,15],zero,zero
               	vpminub	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x1, %xmm0, %xmm1      # xmm1 = xmm0[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15],zero
               	vpminub	%xmm1, %xmm0, %xmm0
               	vpextrb	$0x0, %xmm0, %ecx
               	cmpl	%edx, %ecx
               	cmovlq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movzbq	(%rsi,%rax), %rcx
               	cmpl	%edx, %ecx
               	cmovlq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<smallest_i32_of_u8_ref>:
               	subq	$0x18, %rsp
               	movslq	%edx, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movzbq	(%rsi,%rax), %rax
               	cmpl	%edx, %eax
               	cmovlq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<largest_i64_of_i32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	vpbroadcastd	<rip>, %ymm0 # <addr>
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm1
               	vpmaxsd	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpmaxsd	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpmaxsd	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpmaxsd	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	movslq	%ecx, %rcx
               	cmpq	%rdx, %rcx
               	cmovgq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	(%rsi,%rax,4), %rcx
               	cmpq	%rdx, %rcx
               	cmovgq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<largest_i64_of_i32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movslq	(%rsi,%rax,4), %rax
               	cmpq	%rdx, %rax
               	cmovgq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_i8>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x40, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x20, %rax
               	xorl	%ecx, %ecx
               	vpxor	%xmm1, %xmm1, %xmm1
               	vmovaps	%ymm1, %ymm0
               	leaq	(%rsi,%rcx), %r8
               	vmovups	(%r8), %ymm2
               	vpcmpgtb	<rip>, %ymm2, %ymm2 # <addr>
               	vpand	<rip>, %ymm2, %ymm2 # <addr>
               	vpsadbw	%ymm1, %ymm2, %ymm2
               	vpaddq	%ymm2, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	addl	%ecx, %edx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	cmpb	$0x3, %cs:(%rsi,%rax)
               	setg	%cl
               	movzbq	%cl, %rcx
               	addl	%ecx, %edx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<above_i8_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	cmpb	$0x3, (%rsi,%rax)
               	setg	%al
               	movzbq	%al, %rax
               	addl	%eax, %edx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<upto_i8>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x40, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x20, %rax
               	xorl	%ecx, %ecx
               	vpcmpeqd	%ymm2, %ymm2, %ymm2
               	vpxor	%xmm1, %xmm1, %xmm1
               	vmovaps	%ymm1, %ymm0
               	leaq	(%rsi,%rcx), %r8
               	vmovups	(%r8), %ymm3
               	vpcmpgtb	<rip>, %ymm3, %ymm3 # <addr>
               	vpxor	%ymm2, %ymm3, %ymm3
               	vpand	<rip>, %ymm3, %ymm3 # <addr>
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
               	addq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	leaq	0x1(%rdx), %rcx
               	cmpb	$0x3, (%rsi,%rax)
               	cmovleq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<upto_i8_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	leaq	0x1(%rdx), %rcx
               	cmpb	$0x3, (%rsi,%rax)
               	cmovleq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_int_i8>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x40, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x20, %rax
               	xorl	%ecx, %ecx
               	vpxor	%xmm1, %xmm1, %xmm1
               	vmovaps	%ymm1, %ymm0
               	leaq	(%rsi,%rcx), %r8
               	vmovups	(%r8), %ymm2
               	vpcmpgtb	<rip>, %ymm2, %ymm2 # <addr>
               	vpand	<rip>, %ymm2, %ymm2 # <addr>
               	vpsadbw	%ymm1, %ymm2, %ymm2
               	vpaddq	%ymm2, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	addl	%ecx, %edx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	cmpb	$0x3, %cs:(%rsi,%rax)
               	setg	%cl
               	movzbq	%cl, %rcx
               	addl	%ecx, %edx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<above_int_i8_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	cmpb	$0x3, (%rsi,%rax)
               	setg	%al
               	movzbq	%al, %rax
               	addl	%eax, %edx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<upto_int_i8>:
               	movslq	%edi, %rdi
               	movslq	%edx, %rdx
               	xorl	%eax, %eax
               	cmpl	$0x40, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x20, %rax
               	xorl	%ecx, %ecx
               	vpcmpeqd	%ymm2, %ymm2, %ymm2
               	vpxor	%xmm1, %xmm1, %xmm1
               	vmovaps	%ymm1, %ymm0
               	leaq	(%rsi,%rcx), %r8
               	vmovups	(%r8), %ymm3
               	vpcmpgtb	<rip>, %ymm3, %ymm3 # <addr>
               	vpxor	%ymm2, %ymm3, %ymm3
               	vpand	<rip>, %ymm3, %ymm3 # <addr>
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
               	addq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	cmpb	$0x3, (%rsi,%rax)
               	setg	%cl
               	movzbq	%cl, %rcx
               	leaq	0x1(%rdx), %r8
               	testl	%ecx, %ecx
               	cmoveq	%r8, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<upto_int_i8_ref>:
               	subq	$0x18, %rsp
               	movslq	%edx, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	cmpb	$0x3, (%rsi,%rax)
               	setg	%al
               	movzbq	%al, %rax
               	leaq	0x1(%rdx), %rcx
               	testl	%eax, %eax
               	cmoveq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_long_i8>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x40, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x20, %rax
               	xorl	%ecx, %ecx
               	vpxor	%xmm1, %xmm1, %xmm1
               	vmovaps	%ymm1, %ymm0
               	leaq	(%rsi,%rcx), %r8
               	vmovups	(%r8), %ymm2
               	vpcmpgtb	<rip>, %ymm2, %ymm2 # <addr>
               	vpand	<rip>, %ymm2, %ymm2 # <addr>
               	vpsadbw	%ymm1, %ymm2, %ymm2
               	vpaddq	%ymm2, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	addq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	cmpb	$0x3, (%rsi,%rax)
               	setg	%cl
               	movzbq	%cl, %rcx
               	addq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<above_long_i8_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	cmpb	$0x3, (%rsi,%rax)
               	setg	%al
               	movzbq	%al, %rax
               	addq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<upto_long_i8>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x40, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x20, %rax
               	xorl	%ecx, %ecx
               	vpcmpeqd	%ymm2, %ymm2, %ymm2
               	vpxor	%xmm1, %xmm1, %xmm1
               	vmovaps	%ymm1, %ymm0
               	leaq	(%rsi,%rcx), %r8
               	vmovups	(%r8), %ymm3
               	vpcmpgtb	<rip>, %ymm3, %ymm3 # <addr>
               	vpxor	%ymm2, %ymm3, %ymm3
               	vpand	<rip>, %ymm3, %ymm3 # <addr>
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
               	addq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	leaq	0x1(%rdx), %rcx
               	cmpb	$0x3, (%rsi,%rax)
               	cmovleq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<upto_long_i8_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	leaq	0x1(%rdx), %rcx
               	cmpb	$0x3, (%rsi,%rax)
               	cmovleq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_short_i8>:
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movq	%rdx, %rcx
               	andq	$0xffff, %rcx           # imm = 0xFFFF
               	incq	%rcx
               	cmpb	$0x3, (%rsi,%rax)
               	cmovgq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	movq	%rdx, %rax
               	retq

<above_short_i8_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movq	%rdx, %rcx
               	andq	$0xffff, %rcx           # imm = 0xFFFF
               	incq	%rcx
               	cmpb	$0x3, (%rsi,%rax)
               	cmovgq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_char_i8>:
               	movsbq	%dl, %rdx
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movsbq	%dl, %rcx
               	cmpb	$0x3, (%rsi,%rax)
               	setg	%dl
               	movzbq	%dl, %rdx
               	addl	%ecx, %edx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movsbq	%dl, %rax
               	retq

<above_char_i8_ref>:
               	subq	$0x18, %rsp
               	movsbq	%dl, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movsbq	%dl, %rcx
               	cmpb	$0x3, (%rsi,%rax)
               	setg	%al
               	movzbq	%al, %rax
               	leal	(%rcx,%rax), %edx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movsbq	%dl, %rax
               	addq	$0x18, %rsp
               	retq

<above_u8>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x40, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x20, %rax
               	xorl	%ecx, %ecx
               	vpbroadcastd	<rip>, %ymm2 # <addr>
               	vpxor	%xmm1, %xmm1, %xmm1
               	vmovaps	%ymm1, %ymm0
               	leaq	(%rsi,%rcx), %r8
               	vmovups	(%r8), %ymm3
               	vpxor	<rip>, %ymm3, %ymm3 # <addr>
               	vpxor	<rip>, %ymm2, %ymm4 # <addr>
               	vpcmpgtb	%ymm4, %ymm3, %ymm3
               	vpand	<rip>, %ymm3, %ymm3 # <addr>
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
               	addl	%ecx, %edx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movzbq	(%rsi,%rax), %rcx
               	cmpl	$0x3, %ecx
               	setg	%cl
               	movzbq	%cl, %rcx
               	addl	%ecx, %edx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<above_u8_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movzbq	(%rsi,%rax), %rax
               	cmpl	$0x3, %eax
               	setg	%al
               	movzbq	%al, %rax
               	addl	%eax, %edx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<upto_u8>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x40, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x20, %rax
               	xorl	%ecx, %ecx
               	vpbroadcastd	<rip>, %ymm2 # <addr>
               	vpcmpeqd	%ymm3, %ymm3, %ymm3
               	vpxor	%xmm1, %xmm1, %xmm1
               	vmovaps	%ymm1, %ymm0
               	leaq	(%rsi,%rcx), %r8
               	vmovups	(%r8), %ymm4
               	vpxor	<rip>, %ymm4, %ymm4 # <addr>
               	vpxor	<rip>, %ymm2, %ymm5 # <addr>
               	vpcmpgtb	%ymm5, %ymm4, %ymm4
               	vpxor	%ymm3, %ymm4, %ymm4
               	vpand	<rip>, %ymm4, %ymm4 # <addr>
               	vpsadbw	%ymm1, %ymm4, %ymm4
               	vpaddq	%ymm4, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	addq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	leaq	0x1(%rdx), %rcx
               	movzbq	(%rsi,%rax), %r8
               	cmpl	$0x3, %r8d
               	cmovleq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<upto_u8_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	leaq	0x1(%rdx), %rcx
               	movzbq	(%rsi,%rax), %rax
               	cmpl	$0x3, %eax
               	cmovleq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_int_u8>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x40, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x20, %rax
               	xorl	%ecx, %ecx
               	vpbroadcastd	<rip>, %ymm2 # <addr>
               	vpxor	%xmm1, %xmm1, %xmm1
               	vmovaps	%ymm1, %ymm0
               	leaq	(%rsi,%rcx), %r8
               	vmovups	(%r8), %ymm3
               	vpxor	<rip>, %ymm3, %ymm3 # <addr>
               	vpxor	<rip>, %ymm2, %ymm4 # <addr>
               	vpcmpgtb	%ymm4, %ymm3, %ymm3
               	vpand	<rip>, %ymm3, %ymm3 # <addr>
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
               	addl	%ecx, %edx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movzbq	(%rsi,%rax), %rcx
               	cmpl	$0x3, %ecx
               	setg	%cl
               	movzbq	%cl, %rcx
               	addl	%ecx, %edx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<above_int_u8_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movzbq	(%rsi,%rax), %rax
               	cmpl	$0x3, %eax
               	setg	%al
               	movzbq	%al, %rax
               	addl	%eax, %edx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<upto_int_u8>:
               	movslq	%edi, %rdi
               	movslq	%edx, %rdx
               	xorl	%eax, %eax
               	cmpl	$0x40, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x20, %rax
               	xorl	%ecx, %ecx
               	vpbroadcastd	<rip>, %ymm2 # <addr>
               	vpcmpeqd	%ymm3, %ymm3, %ymm3
               	vpxor	%xmm1, %xmm1, %xmm1
               	vmovaps	%ymm1, %ymm0
               	leaq	(%rsi,%rcx), %r8
               	vmovups	(%r8), %ymm4
               	vpxor	<rip>, %ymm4, %ymm4 # <addr>
               	vpxor	<rip>, %ymm2, %ymm5 # <addr>
               	vpcmpgtb	%ymm5, %ymm4, %ymm4
               	vpxor	%ymm3, %ymm4, %ymm4
               	vpand	<rip>, %ymm4, %ymm4 # <addr>
               	vpsadbw	%ymm1, %ymm4, %ymm4
               	vpaddq	%ymm4, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	addq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movzbq	(%rsi,%rax), %rcx
               	cmpl	$0x3, %ecx
               	setg	%cl
               	movzbq	%cl, %rcx
               	leaq	0x1(%rdx), %r8
               	testl	%ecx, %ecx
               	cmoveq	%r8, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<upto_int_u8_ref>:
               	subq	$0x18, %rsp
               	movslq	%edx, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	%cs:0x8(%rsp), %rax
               	movzbq	(%rsi,%rax), %rax
               	cmpl	$0x3, %eax
               	setg	%al
               	movzbq	%al, %rax
               	leaq	0x1(%rdx), %rcx
               	testl	%eax, %eax
               	cmoveq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_long_u8>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x40, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x20, %rax
               	xorl	%ecx, %ecx
               	vpbroadcastd	<rip>, %ymm2 # <addr>
               	vpxor	%xmm1, %xmm1, %xmm1
               	vmovaps	%ymm1, %ymm0
               	leaq	(%rsi,%rcx), %r8
               	vmovups	(%r8), %ymm3
               	vpxor	<rip>, %ymm3, %ymm3 # <addr>
               	vpxor	<rip>, %ymm2, %ymm4 # <addr>
               	vpcmpgtb	%ymm4, %ymm3, %ymm3
               	vpand	<rip>, %ymm3, %ymm3 # <addr>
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
               	addq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movzbq	(%rsi,%rax), %rcx
               	cmpl	$0x3, %ecx
               	setg	%cl
               	movzbq	%cl, %rcx
               	addq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<above_long_u8_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movzbq	(%rsi,%rax), %rax
               	cmpl	$0x3, %eax
               	setg	%al
               	movzbq	%al, %rax
               	addq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<upto_long_u8>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x40, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x20, %rax
               	xorl	%ecx, %ecx
               	vpbroadcastd	<rip>, %ymm2 # <addr>
               	vpcmpeqd	%ymm3, %ymm3, %ymm3
               	vpxor	%xmm1, %xmm1, %xmm1
               	vmovaps	%ymm1, %ymm0
               	leaq	(%rsi,%rcx), %r8
               	vmovups	(%r8), %ymm4
               	vpxor	<rip>, %ymm4, %ymm4 # <addr>
               	vpxor	<rip>, %ymm2, %ymm5 # <addr>
               	vpcmpgtb	%ymm5, %ymm4, %ymm4
               	vpxor	%ymm3, %ymm4, %ymm4
               	vpand	<rip>, %ymm4, %ymm4 # <addr>
               	vpsadbw	%ymm1, %ymm4, %ymm4
               	vpaddq	%ymm4, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	addq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	leaq	0x1(%rdx), %rcx
               	movzbq	(%rsi,%rax), %r8
               	cmpl	$0x3, %r8d
               	cmovleq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<upto_long_u8_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	leaq	0x1(%rdx), %rcx
               	movzbq	(%rsi,%rax), %rax
               	cmpl	$0x3, %eax
               	cmovleq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_short_u8>:
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movq	%rdx, %rcx
               	andq	$0xffff, %rcx           # imm = 0xFFFF
               	incq	%rcx
               	movzbq	(%rsi,%rax), %r8
               	cmpl	$0x3, %r8d
               	cmovgq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	movq	%rdx, %rax
               	retq

<above_short_u8_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movq	%rdx, %rcx
               	andq	$0xffff, %rcx           # imm = 0xFFFF
               	incq	%rcx
               	movzbq	(%rsi,%rax), %rax
               	cmpl	$0x3, %eax
               	cmovgq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_char_u8>:
               	movsbq	%dl, %rdx
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movsbq	%dl, %rcx
               	movzbq	(%rsi,%rax), %rdx
               	cmpl	$0x3, %edx
               	setg	%dl
               	movzbq	%dl, %rdx
               	addl	%ecx, %edx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movsbq	%dl, %rax
               	retq

<above_char_u8_ref>:
               	subq	$0x18, %rsp
               	movsbq	%dl, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movsbq	%dl, %rcx
               	movzbq	(%rsi,%rax), %rax
               	cmpl	$0x3, %eax
               	setg	%al
               	movzbq	%al, %rax
               	leal	(%rcx,%rax), %edx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movsbq	%dl, %rax
               	addq	$0x18, %rsp
               	retq

<above_i16>:
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	cmpw	$0x3, (%rsi,%rax,2)
               	setg	%cl
               	movzbq	%cl, %rcx
               	addl	%ecx, %edx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<above_i16_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	cmpw	$0x3, (%rsi,%rax,2)
               	setg	%al
               	movzbq	%al, %rax
               	addl	%eax, %edx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<upto_i16>:
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	leaq	0x1(%rdx), %rcx
               	cmpw	$0x3, (%rsi,%rax,2)
               	cmovleq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<upto_i16_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	leaq	0x1(%rdx), %rcx
               	cmpw	$0x3, (%rsi,%rax,2)
               	cmovleq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_int_i16>:
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	cmpw	$0x3, (%rsi,%rax,2)
               	setg	%cl
               	movzbq	%cl, %rcx
               	addl	%ecx, %edx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<above_int_i16_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	cmpw	$0x3, (%rsi,%rax,2)
               	setg	%al
               	movzbq	%al, %rax
               	addl	%eax, %edx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<upto_int_i16>:
               	movslq	%edx, %rdx
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	cmpw	$0x3, (%rsi,%rax,2)
               	setg	%cl
               	movzbq	%cl, %rcx
               	leaq	0x1(%rdx), %r8
               	testl	%ecx, %ecx
               	cmoveq	%r8, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<upto_int_i16_ref>:
               	subq	$0x18, %rsp
               	movslq	%edx, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	cmpw	$0x3, (%rsi,%rax,2)
               	setg	%al
               	movzbq	%al, %rax
               	leaq	0x1(%rdx), %rcx
               	testl	%eax, %eax
               	cmoveq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_long_i16>:
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	cmpw	$0x3, (%rsi,%rax,2)
               	setg	%cl
               	movzbq	%cl, %rcx
               	addq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<above_long_i16_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	cmpw	$0x3, (%rsi,%rax,2)
               	setg	%al
               	movzbq	%al, %rax
               	addq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<upto_long_i16>:
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	leaq	0x1(%rdx), %rcx
               	cmpw	$0x3, (%rsi,%rax,2)
               	cmovleq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<upto_long_i16_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	leaq	0x1(%rdx), %rcx
               	cmpw	$0x3, (%rsi,%rax,2)
               	cmovleq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_short_i16>:
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movq	%rdx, %rcx
               	andq	$0xffff, %rcx           # imm = 0xFFFF
               	incq	%rcx
               	cmpw	$0x3, (%rsi,%rax,2)
               	cmovgq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	movq	%rdx, %rax
               	retq

<above_short_i16_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movq	%rdx, %rcx
               	andq	$0xffff, %rcx           # imm = 0xFFFF
               	incq	%rcx
               	cmpw	$0x3, (%rsi,%rax,2)
               	cmovgq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_char_i16>:
               	movsbq	%dl, %rdx
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movsbq	%dl, %rcx
               	cmpw	$0x3, (%rsi,%rax,2)
               	setg	%dl
               	movzbq	%dl, %rdx
               	addl	%ecx, %edx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movsbq	%dl, %rax
               	retq

<above_char_i16_ref>:
               	subq	$0x18, %rsp
               	movsbq	%dl, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movsbq	%dl, %rcx
               	cmpw	$0x3, (%rsi,%rax,2)
               	setg	%al
               	movzbq	%al, %rax
               	leal	(%rcx,%rax), %edx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movsbq	%dl, %rax
               	addq	$0x18, %rsp
               	retq

<above_u16>:
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movzwq	(%rsi,%rax,2), %rcx
               	cmpl	$0x3, %ecx
               	setg	%cl
               	movzbq	%cl, %rcx
               	addl	%ecx, %edx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<above_u16_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movzwq	(%rsi,%rax,2), %rax
               	cmpl	$0x3, %eax
               	setg	%al
               	movzbq	%al, %rax
               	addl	%eax, %edx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<upto_u16>:
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	leaq	0x1(%rdx), %rcx
               	movzwq	(%rsi,%rax,2), %r8
               	cmpl	$0x3, %r8d
               	cmovleq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<upto_u16_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	leaq	0x1(%rdx), %rcx
               	movzwq	(%rsi,%rax,2), %rax
               	cmpl	$0x3, %eax
               	cmovleq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_int_u16>:
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movzwq	(%rsi,%rax,2), %rcx
               	cmpl	$0x3, %ecx
               	setg	%cl
               	movzbq	%cl, %rcx
               	addl	%ecx, %edx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<above_int_u16_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movzwq	(%rsi,%rax,2), %rax
               	cmpl	$0x3, %eax
               	setg	%al
               	movzbq	%al, %rax
               	addl	%eax, %edx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<upto_int_u16>:
               	movslq	%edx, %rdx
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movzwq	(%rsi,%rax,2), %rcx
               	cmpl	$0x3, %ecx
               	setg	%cl
               	movzbq	%cl, %rcx
               	leaq	0x1(%rdx), %r8
               	testl	%ecx, %ecx
               	cmoveq	%r8, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<upto_int_u16_ref>:
               	subq	$0x18, %rsp
               	movslq	%edx, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	%cs:0x8(%rsp), %rax
               	movzwq	(%rsi,%rax,2), %rax
               	cmpl	$0x3, %eax
               	setg	%al
               	movzbq	%al, %rax
               	leaq	0x1(%rdx), %rcx
               	testl	%eax, %eax
               	cmoveq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_long_u16>:
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movzwq	(%rsi,%rax,2), %rcx
               	cmpl	$0x3, %ecx
               	setg	%cl
               	movzbq	%cl, %rcx
               	addq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<above_long_u16_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movzwq	(%rsi,%rax,2), %rax
               	cmpl	$0x3, %eax
               	setg	%al
               	movzbq	%al, %rax
               	addq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<upto_long_u16>:
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	leaq	0x1(%rdx), %rcx
               	movzwq	(%rsi,%rax,2), %r8
               	cmpl	$0x3, %r8d
               	cmovleq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<upto_long_u16_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	leaq	0x1(%rdx), %rcx
               	movzwq	(%rsi,%rax,2), %rax
               	cmpl	$0x3, %eax
               	cmovleq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_short_u16>:
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movq	%rdx, %rcx
               	andq	$0xffff, %rcx           # imm = 0xFFFF
               	incq	%rcx
               	movzwq	(%rsi,%rax,2), %r8
               	cmpl	$0x3, %r8d
               	cmovgq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	movq	%rdx, %rax
               	retq

<above_short_u16_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movq	%rdx, %rcx
               	andq	$0xffff, %rcx           # imm = 0xFFFF
               	incq	%rcx
               	movzwq	(%rsi,%rax,2), %rax
               	cmpl	$0x3, %eax
               	cmovgq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_char_u16>:
               	movsbq	%dl, %rdx
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movsbq	%dl, %rcx
               	movzwq	(%rsi,%rax,2), %rdx
               	cmpl	$0x3, %edx
               	setg	%dl
               	movzbq	%dl, %rdx
               	addl	%ecx, %edx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movsbq	%dl, %rax
               	retq

<above_char_u16_ref>:
               	subq	$0x18, %rsp
               	movsbq	%dl, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movsbq	%dl, %rcx
               	movzwq	(%rsi,%rax,2), %rax
               	cmpl	$0x3, %eax
               	setg	%al
               	movzbq	%al, %rax
               	leal	(%rcx,%rax), %edx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movsbq	%dl, %rax
               	addq	$0x18, %rsp
               	retq

<above_i32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm1
               	vpcmpgtd	<rip>, %ymm1, %ymm1 # <addr>
               	vpsubd	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	addl	%ecx, %edx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	cmpl	$0x3, (%rsi,%rax,4)
               	setg	%cl
               	movzbq	%cl, %rcx
               	addl	%ecx, %edx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<above_i32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	cmpl	$0x3, (%rsi,%rax,4)
               	setg	%al
               	movzbq	%al, %rax
               	addl	%eax, %edx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<upto_i32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	vpcmpeqd	%ymm1, %ymm1, %ymm1
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm2
               	vpcmpgtd	<rip>, %ymm2, %ymm2 # <addr>
               	vpxor	%ymm1, %ymm2, %ymm2
               	vpsubd	%ymm2, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	addq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	leaq	0x1(%rdx), %rcx
               	cmpl	$0x3, (%rsi,%rax,4)
               	cmovleq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<upto_i32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	leaq	0x1(%rdx), %rcx
               	cmpl	$0x3, (%rsi,%rax,4)
               	cmovleq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_int_i32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm1
               	vpcmpgtd	<rip>, %ymm1, %ymm1 # <addr>
               	vpsubd	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	addl	%ecx, %edx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	cmpl	$0x3, (%rsi,%rax,4)
               	setg	%cl
               	movzbq	%cl, %rcx
               	addl	%ecx, %edx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<above_int_i32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	cmpl	$0x3, (%rsi,%rax,4)
               	setg	%al
               	movzbq	%al, %rax
               	addl	%eax, %edx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<upto_int_i32>:
               	movslq	%edi, %rdi
               	movslq	%edx, %rdx
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	vpcmpeqd	%ymm1, %ymm1, %ymm1
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm2
               	vpcmpgtd	<rip>, %ymm2, %ymm2 # <addr>
               	vpxor	%ymm1, %ymm2, %ymm2
               	vpsubd	%ymm2, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	addq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	cmpl	$0x3, (%rsi,%rax,4)
               	setg	%cl
               	movzbq	%cl, %rcx
               	leaq	0x1(%rdx), %r8
               	testl	%ecx, %ecx
               	cmoveq	%r8, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<upto_int_i32_ref>:
               	subq	$0x18, %rsp
               	movslq	%edx, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	cmpl	$0x3, (%rsi,%rax,4)
               	setg	%al
               	movzbq	%al, %rax
               	leaq	0x1(%rdx), %rcx
               	testl	%eax, %eax
               	cmoveq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_long_i32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm1
               	vpcmpgtd	<rip>, %ymm1, %ymm1 # <addr>
               	vpsubd	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	addq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	cmpl	$0x3, (%rsi,%rax,4)
               	setg	%cl
               	movzbq	%cl, %rcx
               	addq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<above_long_i32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	cmpl	$0x3, (%rsi,%rax,4)
               	setg	%al
               	movzbq	%al, %rax
               	addq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<upto_long_i32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	vpcmpeqd	%ymm1, %ymm1, %ymm1
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm2
               	vpcmpgtd	<rip>, %ymm2, %ymm2 # <addr>
               	vpxor	%ymm1, %ymm2, %ymm2
               	vpsubd	%ymm2, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	addq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	leaq	0x1(%rdx), %rcx
               	cmpl	$0x3, (%rsi,%rax,4)
               	cmovleq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<upto_long_i32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	leaq	0x1(%rdx), %rcx
               	cmpl	$0x3, (%rsi,%rax,4)
               	cmovleq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_short_i32>:
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movq	%rdx, %rcx
               	andq	$0xffff, %rcx           # imm = 0xFFFF
               	incq	%rcx
               	cmpl	$0x3, (%rsi,%rax,4)
               	cmovgq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	movq	%rdx, %rax
               	retq

<above_short_i32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movq	%rdx, %rcx
               	andq	$0xffff, %rcx           # imm = 0xFFFF
               	incq	%rcx
               	cmpl	$0x3, (%rsi,%rax,4)
               	cmovgq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_char_i32>:
               	movsbq	%dl, %rdx
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movsbq	%dl, %rcx
               	cmpl	$0x3, (%rsi,%rax,4)
               	setg	%dl
               	movzbq	%dl, %rdx
               	addl	%ecx, %edx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movsbq	%dl, %rax
               	retq

<above_char_i32_ref>:
               	subq	$0x18, %rsp
               	movsbq	%dl, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movsbq	%dl, %rcx
               	cmpl	$0x3, (%rsi,%rax,4)
               	setg	%al
               	movzbq	%al, %rax
               	leal	(%rcx,%rax), %edx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movsbq	%dl, %rax
               	addq	$0x18, %rsp
               	retq

<above_u32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	vpbroadcastd	<rip>, %ymm1 # <addr>
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm2
               	vpxor	<rip>, %ymm2, %ymm2 # <addr>
               	vpxor	<rip>, %ymm1, %ymm3 # <addr>
               	vpcmpgtd	%ymm3, %ymm2, %ymm2
               	vpsubd	%ymm2, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	addl	%ecx, %edx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	cmpl	$0x3, (%rsi,%rax,4)
               	seta	%cl
               	movzbq	%cl, %rcx
               	addl	%ecx, %edx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<above_u32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	cmpl	$0x3, (%rsi,%rax,4)
               	seta	%al
               	movzbq	%al, %rax
               	addl	%eax, %edx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<upto_u32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	vpbroadcastd	<rip>, %ymm1 # <addr>
               	vpcmpeqd	%ymm2, %ymm2, %ymm2
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm3
               	vpxor	<rip>, %ymm3, %ymm3 # <addr>
               	vpxor	<rip>, %ymm1, %ymm4 # <addr>
               	vpcmpgtd	%ymm4, %ymm3, %ymm3
               	vpxor	%ymm2, %ymm3, %ymm3
               	vpsubd	%ymm3, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	addq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	cmpl	$0x4, (%rsi,%rax,4)
               	adcq	$0x0, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<upto_u32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	cmpl	$0x4, (%rsi,%rax,4)
               	adcq	$0x0, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_int_u32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	vpbroadcastd	<rip>, %ymm1 # <addr>
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm2
               	vpxor	<rip>, %ymm2, %ymm2 # <addr>
               	vpxor	<rip>, %ymm1, %ymm3 # <addr>
               	vpcmpgtd	%ymm3, %ymm2, %ymm2
               	vpsubd	%ymm2, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	addl	%ecx, %edx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	cmpl	$0x3, (%rsi,%rax,4)
               	seta	%cl
               	movzbq	%cl, %rcx
               	addl	%ecx, %edx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<above_int_u32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	cmpl	$0x3, (%rsi,%rax,4)
               	seta	%al
               	movzbq	%al, %rax
               	addl	%eax, %edx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<upto_int_u32>:
               	movslq	%edi, %rdi
               	movslq	%edx, %rdx
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	vpbroadcastd	<rip>, %ymm1 # <addr>
               	vpcmpeqd	%ymm2, %ymm2, %ymm2
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm3
               	vpxor	<rip>, %ymm3, %ymm3 # <addr>
               	vpxor	<rip>, %ymm1, %ymm4 # <addr>
               	vpcmpgtd	%ymm4, %ymm3, %ymm3
               	vpxor	%ymm2, %ymm3, %ymm3
               	vpsubd	%ymm3, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	addq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	cmpl	$0x3, (%rsi,%rax,4)
               	seta	%cl
               	movzbq	%cl, %rcx
               	leaq	0x1(%rdx), %r8
               	testl	%ecx, %ecx
               	cmoveq	%r8, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<upto_int_u32_ref>:
               	subq	$0x18, %rsp
               	movslq	%edx, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	cmpl	$0x3, (%rsi,%rax,4)
               	seta	%al
               	movzbq	%al, %rax
               	leaq	0x1(%rdx), %rcx
               	testl	%eax, %eax
               	cmoveq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_long_u32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	vpbroadcastd	<rip>, %ymm1 # <addr>
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm2
               	vpxor	<rip>, %ymm2, %ymm2 # <addr>
               	vpxor	<rip>, %ymm1, %ymm3 # <addr>
               	vpcmpgtd	%ymm3, %ymm2, %ymm2
               	vpsubd	%ymm2, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	addq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	cmpl	$0x3, (%rsi,%rax,4)
               	seta	%cl
               	movzbq	%cl, %rcx
               	addq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<above_long_u32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	cmpl	$0x3, (%rsi,%rax,4)
               	seta	%al
               	movzbq	%al, %rax
               	addq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<upto_long_u32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	vpbroadcastd	<rip>, %ymm1 # <addr>
               	vpcmpeqd	%ymm2, %ymm2, %ymm2
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm3
               	vpxor	<rip>, %ymm3, %ymm3 # <addr>
               	vpxor	<rip>, %ymm1, %ymm4 # <addr>
               	vpcmpgtd	%ymm4, %ymm3, %ymm3
               	vpxor	%ymm2, %ymm3, %ymm3
               	vpsubd	%ymm3, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	addq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	cmpl	$0x4, (%rsi,%rax,4)
               	adcq	$0x0, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<upto_long_u32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	cmpl	$0x4, (%rsi,%rax,4)
               	adcq	$0x0, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_short_u32>:
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movq	%rdx, %rcx
               	andq	$0xffff, %rcx           # imm = 0xFFFF
               	incq	%rcx
               	cmpl	$0x3, (%rsi,%rax,4)
               	cmovaq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	movq	%rdx, %rax
               	retq

<above_short_u32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movq	%rdx, %rcx
               	andq	$0xffff, %rcx           # imm = 0xFFFF
               	incq	%rcx
               	cmpl	$0x3, (%rsi,%rax,4)
               	cmovaq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_char_u32>:
               	movsbq	%dl, %rdx
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movsbq	%dl, %rcx
               	cmpl	$0x3, (%rsi,%rax,4)
               	seta	%dl
               	movzbq	%dl, %rdx
               	addl	%ecx, %edx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movsbq	%dl, %rax
               	retq

<above_char_u32_ref>:
               	subq	$0x18, %rsp
               	movsbq	%dl, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movsbq	%dl, %rcx
               	cmpl	$0x3, (%rsi,%rax,4)
               	seta	%al
               	movzbq	%al, %rax
               	leal	(%rcx,%rax), %edx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movsbq	%dl, %rax
               	addq	$0x18, %rsp
               	retq

<above_i64>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm1
               	vpcmpgtq	<rip>, %ymm1, %ymm1 # <addr>
               	vpsubq	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	addl	%ecx, %edx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	cmpq	$0x3, (%rsi,%rax,8)
               	setg	%cl
               	movzbq	%cl, %rcx
               	addl	%ecx, %edx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<above_i64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	cmpq	$0x3, (%rsi,%rax,8)
               	setg	%al
               	movzbq	%al, %rax
               	addl	%eax, %edx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<upto_i64>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	xorl	%ecx, %ecx
               	vpcmpeqd	%ymm1, %ymm1, %ymm1
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm2
               	vpcmpgtq	<rip>, %ymm2, %ymm2 # <addr>
               	vpxor	%ymm1, %ymm2, %ymm2
               	vpsubq	%ymm2, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	addq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	leaq	%cs:0x1(%rdx), %rcx
               	cmpq	$0x3, (%rsi,%rax,8)
               	cmovleq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<upto_i64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	leaq	0x1(%rdx), %rcx
               	cmpq	$0x3, (%rsi,%rax,8)
               	cmovleq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_int_i64>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm1
               	vpcmpgtq	<rip>, %ymm1, %ymm1 # <addr>
               	vpsubq	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	addl	%ecx, %edx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	cmpq	$0x3, (%rsi,%rax,8)
               	setg	%cl
               	movzbq	%cl, %rcx
               	addl	%ecx, %edx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<above_int_i64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	cmpq	$0x3, (%rsi,%rax,8)
               	setg	%al
               	movzbq	%al, %rax
               	addl	%eax, %edx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<upto_int_i64>:
               	movslq	%edi, %rdi
               	movslq	%edx, %rdx
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	xorl	%ecx, %ecx
               	vpcmpeqd	%ymm1, %ymm1, %ymm1
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm2
               	vpcmpgtq	<rip>, %ymm2, %ymm2 # <addr>
               	vpxor	%ymm1, %ymm2, %ymm2
               	vpsubq	%ymm2, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	addq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	cmpq	$0x3, (%rsi,%rax,8)
               	setg	%cl
               	movzbq	%cl, %rcx
               	leaq	0x1(%rdx), %r8
               	testl	%ecx, %ecx
               	cmoveq	%r8, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<upto_int_i64_ref>:
               	subq	$0x18, %rsp
               	movslq	%edx, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	cmpq	$0x3, (%rsi,%rax,8)
               	setg	%al
               	movzbq	%al, %rax
               	leaq	0x1(%rdx), %rcx
               	testl	%eax, %eax
               	cmoveq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_long_i64>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm1
               	vpcmpgtq	<rip>, %ymm1, %ymm1 # <addr>
               	vpsubq	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	addq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	cmpq	$0x3, %cs:(%rsi,%rax,8)
               	setg	%cl
               	movzbq	%cl, %rcx
               	addq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<above_long_i64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	cmpq	$0x3, (%rsi,%rax,8)
               	setg	%al
               	movzbq	%al, %rax
               	addq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<upto_long_i64>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	xorl	%ecx, %ecx
               	vpcmpeqd	%ymm1, %ymm1, %ymm1
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm2
               	vpcmpgtq	<rip>, %ymm2, %ymm2 # <addr>
               	vpxor	%ymm1, %ymm2, %ymm2
               	vpsubq	%ymm2, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	addq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	leaq	%cs:0x1(%rdx), %rcx
               	cmpq	$0x3, (%rsi,%rax,8)
               	cmovleq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<upto_long_i64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	leaq	0x1(%rdx), %rcx
               	cmpq	$0x3, (%rsi,%rax,8)
               	cmovleq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_short_i64>:
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movq	%rdx, %rcx
               	andq	$0xffff, %rcx           # imm = 0xFFFF
               	incq	%rcx
               	cmpq	$0x3, (%rsi,%rax,8)
               	cmovgq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	movq	%rdx, %rax
               	retq

<above_short_i64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movq	%rdx, %rcx
               	andq	$0xffff, %rcx           # imm = 0xFFFF
               	incq	%rcx
               	cmpq	$0x3, (%rsi,%rax,8)
               	cmovgq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_char_i64>:
               	movsbq	%dl, %rdx
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movsbq	%dl, %rcx
               	cmpq	$0x3, (%rsi,%rax,8)
               	setg	%dl
               	movzbq	%dl, %rdx
               	addl	%ecx, %edx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movsbq	%dl, %rax
               	retq

<above_char_i64_ref>:
               	subq	$0x18, %rsp
               	movsbq	%dl, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movsbq	%dl, %rcx
               	cmpq	$0x3, (%rsi,%rax,8)
               	setg	%al
               	movzbq	%al, %rax
               	leal	(%rcx,%rax), %edx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movsbq	%dl, %rax
               	addq	$0x18, %rsp
               	retq

<above_u64>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	xorl	%ecx, %ecx
               	vpbroadcastq	<rip>, %ymm1 # <addr>
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm2
               	vpxor	<rip>, %ymm2, %ymm2 # <addr>
               	vpxor	<rip>, %ymm1, %ymm3 # <addr>
               	vpcmpgtq	%ymm3, %ymm2, %ymm2
               	vpsubq	%ymm2, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	addl	%ecx, %edx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	cmpq	$0x3, (%rsi,%rax,8)
               	seta	%cl
               	movzbq	%cl, %rcx
               	addl	%ecx, %edx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<above_u64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	cmpq	$0x3, (%rsi,%rax,8)
               	seta	%al
               	movzbq	%al, %rax
               	addl	%eax, %edx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<upto_u64>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	xorl	%ecx, %ecx
               	vpbroadcastq	<rip>, %ymm1 # <addr>
               	vpcmpeqd	%ymm2, %ymm2, %ymm2
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm3
               	vpxor	<rip>, %ymm3, %ymm3 # <addr>
               	vpxor	<rip>, %ymm1, %ymm4 # <addr>
               	vpcmpgtq	%ymm4, %ymm3, %ymm3
               	vpxor	%ymm2, %ymm3, %ymm3
               	vpsubq	%ymm3, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	addq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	cmpq	$0x4, (%rsi,%rax,8)
               	adcq	$0x0, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<upto_u64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	cmpq	$0x4, (%rsi,%rax,8)
               	adcq	$0x0, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_int_u64>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	xorl	%ecx, %ecx
               	vpbroadcastq	<rip>, %ymm1 # <addr>
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm2
               	vpxor	<rip>, %ymm2, %ymm2 # <addr>
               	vpxor	<rip>, %ymm1, %ymm3 # <addr>
               	vpcmpgtq	%ymm3, %ymm2, %ymm2
               	vpsubq	%ymm2, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	addl	%ecx, %edx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	cmpq	$0x3, (%rsi,%rax,8)
               	seta	%cl
               	movzbq	%cl, %rcx
               	addl	%ecx, %edx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<above_int_u64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	cmpq	$0x3, (%rsi,%rax,8)
               	seta	%al
               	movzbq	%al, %rax
               	addl	%eax, %edx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<upto_int_u64>:
               	movslq	%edi, %rdi
               	movslq	%edx, %rdx
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	xorl	%ecx, %ecx
               	vpbroadcastq	<rip>, %ymm1 # <addr>
               	vpcmpeqd	%ymm2, %ymm2, %ymm2
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm3
               	vpxor	<rip>, %ymm3, %ymm3 # <addr>
               	vpxor	<rip>, %ymm1, %ymm4 # <addr>
               	vpcmpgtq	%ymm4, %ymm3, %ymm3
               	vpxor	%ymm2, %ymm3, %ymm3
               	vpsubq	%ymm3, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	addq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	cmpq	$0x3, (%rsi,%rax,8)
               	seta	%cl
               	movzbq	%cl, %rcx
               	leaq	0x1(%rdx), %r8
               	testl	%ecx, %ecx
               	cmoveq	%r8, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<upto_int_u64_ref>:
               	subq	$0x18, %rsp
               	movslq	%edx, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	cmpq	$0x3, (%rsi,%rax,8)
               	seta	%al
               	movzbq	%al, %rax
               	leaq	0x1(%rdx), %rcx
               	testl	%eax, %eax
               	cmoveq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_long_u64>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	xorl	%ecx, %ecx
               	vpbroadcastq	<rip>, %ymm1 # <addr>
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm2
               	vpxor	<rip>, %ymm2, %ymm2 # <addr>
               	vpxor	<rip>, %ymm1, %ymm3 # <addr>
               	vpcmpgtq	%ymm3, %ymm2, %ymm2
               	vpsubq	%ymm2, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	addq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	cmpq	$0x3, (%rsi,%rax,8)
               	seta	%cl
               	movzbq	%cl, %rcx
               	addq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<above_long_u64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	cmpq	$0x3, (%rsi,%rax,8)
               	seta	%al
               	movzbq	%al, %rax
               	addq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<upto_long_u64>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	xorl	%ecx, %ecx
               	vpbroadcastq	<rip>, %ymm1 # <addr>
               	vpcmpeqd	%ymm2, %ymm2, %ymm2
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm3
               	vpxor	<rip>, %ymm3, %ymm3 # <addr>
               	vpxor	<rip>, %ymm1, %ymm4 # <addr>
               	vpcmpgtq	%ymm4, %ymm3, %ymm3
               	vpxor	%ymm2, %ymm3, %ymm3
               	vpsubq	%ymm3, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	addq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	cmpq	$0x4, (%rsi,%rax,8)
               	adcq	$0x0, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<upto_long_u64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	cmpq	$0x4, (%rsi,%rax,8)
               	adcq	$0x0, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_short_u64>:
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movq	%rdx, %rcx
               	andq	$0xffff, %rcx           # imm = 0xFFFF
               	incq	%rcx
               	cmpq	$0x3, (%rsi,%rax,8)
               	cmovaq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	movq	%rdx, %rax
               	retq

<above_short_u64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movq	%rdx, %rcx
               	andq	$0xffff, %rcx           # imm = 0xFFFF
               	incq	%rcx
               	cmpq	$0x3, (%rsi,%rax,8)
               	cmovaq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_char_u64>:
               	movsbq	%dl, %rdx
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movsbq	%dl, %rcx
               	cmpq	$0x3, (%rsi,%rax,8)
               	seta	%dl
               	movzbq	%dl, %rdx
               	addl	%ecx, %edx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movsbq	%dl, %rax
               	retq

<above_char_u64_ref>:
               	subq	$0x18, %rsp
               	movsbq	%dl, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movsbq	%dl, %rcx
               	cmpq	$0x3, (%rsi,%rax,8)
               	seta	%al
               	movzbq	%al, %rax
               	leal	(%rcx,%rax), %edx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movsbq	%dl, %rax
               	addq	$0x18, %rsp
               	retq

<above_f32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	vmovss	<rip>, %xmm0 # <addr>
               	vbroadcastss	%xmm0, %ymm1
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm2
               	vcmpltps	%ymm2, %ymm1, %ymm2
               	vpsubd	%ymm2, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	addl	%ecx, %edx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	vmovss	(%rsi,%rax,4), %xmm0
               	vcomiss	<rip>, %xmm0 # <addr>
               	seta	%cl
               	movzbq	%cl, %rcx
               	addl	%ecx, %edx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<above_f32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movss	(%rsi,%rax,4), %xmm0
               	comiss	<rip>, %xmm0 # <addr>
               	seta	%al
               	movzbq	%al, %rax
               	addl	%eax, %edx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<upto_f32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	vmovss	<rip>, %xmm1 # <addr>
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	vmovss	<rip>, %xmm0 # <addr>
               	vbroadcastss	%xmm0, %ymm2
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm3
               	vcmpleps	%ymm2, %ymm3, %ymm3
               	vpsubd	%ymm3, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddd	%xmm0, %xmm2, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm2      # xmm2 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddd	%xmm2, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm2      # xmm2 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpaddd	%xmm2, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	addq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	leaq	0x1(%rdx), %rcx
               	vmovss	(%rsi,%rax,4), %xmm0
               	vcomiss	%xmm0, %xmm1
               	cmovaeq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<upto_f32_ref>:
               	subq	$0x18, %rsp
               	movss	<rip>, %xmm0 # <addr>
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	leaq	0x1(%rdx), %rcx
               	movss	(%rsi,%rax,4), %xmm1
               	comiss	%xmm1, %xmm0
               	cmovaeq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_int_f32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	vmovss	<rip>, %xmm0 # <addr>
               	vbroadcastss	%xmm0, %ymm1
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm2
               	vcmpltps	%ymm2, %ymm1, %ymm2
               	vpsubd	%ymm2, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	addl	%ecx, %edx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	vmovss	(%rsi,%rax,4), %xmm0
               	vcomiss	<rip>, %xmm0 # <addr>
               	seta	%cl
               	movzbq	%cl, %rcx
               	addl	%ecx, %edx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<above_int_f32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movss	(%rsi,%rax,4), %xmm0
               	comiss	<rip>, %xmm0 # <addr>
               	seta	%al
               	movzbq	%al, %rax
               	addl	%eax, %edx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<upto_int_f32>:
               	movslq	%edi, %rdi
               	movslq	%edx, %rdx
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	vmovss	<rip>, %xmm0 # <addr>
               	vbroadcastss	%xmm0, %ymm1
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm2
               	vcmpnltps	%ymm2, %ymm1, %ymm2
               	vpsubd	%ymm2, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	addq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	vmovss	(%rsi,%rax,4), %xmm0
               	vcomiss	<rip>, %xmm0 # <addr>
               	seta	%cl
               	movzbq	%cl, %rcx
               	leaq	0x1(%rdx), %r8
               	testq	%rcx, %rcx
               	cmoveq	%r8, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<upto_int_f32_ref>:
               	subq	$0x18, %rsp
               	movslq	%edx, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movss	(%rsi,%rax,4), %xmm0
               	comiss	<rip>, %xmm0 # <addr>
               	seta	%al
               	movzbq	%al, %rax
               	leaq	0x1(%rdx), %rcx
               	testq	%rax, %rax
               	cmoveq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_long_f32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	vmovss	<rip>, %xmm0 # <addr>
               	vbroadcastss	%xmm0, %ymm1
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm2
               	vcmpltps	%ymm2, %ymm1, %ymm2
               	vpsubd	%ymm2, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	addq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	vmovss	(%rsi,%rax,4), %xmm0
               	vcomiss	<rip>, %xmm0 # <addr>
               	seta	%cl
               	movzbq	%cl, %rcx
               	addq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<above_long_f32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movss	(%rsi,%rax,4), %xmm0
               	comiss	<rip>, %xmm0 # <addr>
               	seta	%al
               	movzbq	%al, %rax
               	addq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<upto_long_f32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	vmovss	<rip>, %xmm1 # <addr>
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	vmovss	<rip>, %xmm0 # <addr>
               	vbroadcastss	%xmm0, %ymm2
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm3
               	vcmpleps	%ymm2, %ymm3, %ymm3
               	vpsubd	%ymm3, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddd	%xmm0, %xmm2, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm2      # xmm2 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddd	%xmm2, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm2      # xmm2 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpaddd	%xmm2, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	addq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	leaq	0x1(%rdx), %rcx
               	vmovss	(%rsi,%rax,4), %xmm0
               	vcomiss	%xmm0, %xmm1
               	cmovaeq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<upto_long_f32_ref>:
               	subq	$0x18, %rsp
               	movss	<rip>, %xmm0 # <addr>
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	leaq	0x1(%rdx), %rcx
               	movss	(%rsi,%rax,4), %xmm1
               	comiss	%xmm1, %xmm0
               	cmovaeq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_short_f32>:
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movq	%rdx, %rcx
               	andq	$0xffff, %rcx           # imm = 0xFFFF
               	incq	%rcx
               	movss	(%rsi,%rax,4), %xmm0
               	comiss	<rip>, %xmm0 # <addr>
               	cmovaq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	movq	%rdx, %rax
               	retq

<above_short_f32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	%cs:0x8(%rsp), %rax
               	movq	%rdx, %rcx
               	andq	$0xffff, %rcx           # imm = 0xFFFF
               	incq	%rcx
               	movss	(%rsi,%rax,4), %xmm0
               	comiss	<rip>, %xmm0 # <addr>
               	cmovaq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_char_f32>:
               	movsbq	%dl, %rdx
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movsbq	%dl, %rcx
               	movss	(%rsi,%rax,4), %xmm0
               	comiss	<rip>, %xmm0 # <addr>
               	seta	%dl
               	movzbq	%dl, %rdx
               	addl	%ecx, %edx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movsbq	%dl, %rax
               	retq

<above_char_f32_ref>:
               	subq	$0x18, %rsp
               	movsbq	%dl, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	%cs:0x8(%rsp), %rax
               	movsbq	%dl, %rcx
               	movss	(%rsi,%rax,4), %xmm0
               	comiss	<rip>, %xmm0 # <addr>
               	seta	%al
               	movzbq	%al, %rax
               	leal	(%rcx,%rax), %edx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movsbq	%dl, %rax
               	addq	$0x18, %rsp
               	retq

<above_f64>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	xorl	%ecx, %ecx
               	vmovsd	<rip>, %xmm0 # <addr>
               	vbroadcastsd	%xmm0, %ymm1
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm2
               	vcmpltpd	%ymm2, %ymm1, %ymm2
               	vpsubq	%ymm2, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	addl	%ecx, %edx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	vmovq	(%rsi,%rax,8), %xmm0
               	vcomisd	<rip>, %xmm0 # <addr>
               	seta	%cl
               	movzbq	%cl, %rcx
               	addl	%ecx, %edx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<above_f64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	vmovq	(%rsi,%rax,8), %xmm0
               	comisd	<rip>, %xmm0 # <addr>
               	seta	%al
               	movzbq	%al, %rax
               	addl	%eax, %edx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<upto_f64>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	vmovsd	<rip>, %xmm1 # <addr>
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	xorl	%ecx, %ecx
               	vmovsd	<rip>, %xmm0 # <addr>
               	vbroadcastsd	%xmm0, %ymm2
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm3
               	vcmplepd	%ymm2, %ymm3, %ymm3
               	vpsubq	%ymm3, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm2, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm2      # xmm2 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm2, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	addq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	leaq	0x1(%rdx), %rcx
               	vmovq	(%rsi,%rax,8), %xmm0
               	vcomisd	%xmm0, %xmm1
               	cmovaeq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<upto_f64_ref>:
               	subq	$0x18, %rsp
               	movsd	<rip>, %xmm0 # <addr>
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	leaq	0x1(%rdx), %rcx
               	vmovq	(%rsi,%rax,8), %xmm1
               	comisd	%xmm1, %xmm0
               	cmovaeq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_int_f64>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	xorl	%ecx, %ecx
               	vmovsd	<rip>, %xmm0 # <addr>
               	vbroadcastsd	%xmm0, %ymm1
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm2
               	vcmpltpd	%ymm2, %ymm1, %ymm2
               	vpsubq	%ymm2, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	addl	%ecx, %edx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	vmovq	(%rsi,%rax,8), %xmm0
               	vcomisd	<rip>, %xmm0 # <addr>
               	seta	%cl
               	movzbq	%cl, %rcx
               	addl	%ecx, %edx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<above_int_f64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	vmovq	(%rsi,%rax,8), %xmm0
               	comisd	<rip>, %xmm0 # <addr>
               	seta	%al
               	movzbq	%al, %rax
               	addl	%eax, %edx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<upto_int_f64>:
               	movslq	%edi, %rdi
               	movslq	%edx, %rdx
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	xorl	%ecx, %ecx
               	vmovsd	<rip>, %xmm0 # <addr>
               	vbroadcastsd	%xmm0, %ymm1
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm2
               	vcmpnltpd	%ymm2, %ymm1, %ymm2
               	vpsubq	%ymm2, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	addq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	vmovq	(%rsi,%rax,8), %xmm0
               	vcomisd	<rip>, %xmm0 # <addr>
               	seta	%cl
               	movzbq	%cl, %rcx
               	leaq	0x1(%rdx), %r8
               	testq	%rcx, %rcx
               	cmoveq	%r8, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<upto_int_f64_ref>:
               	subq	$0x18, %rsp
               	movslq	%edx, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	vmovq	(%rsi,%rax,8), %xmm0
               	comisd	<rip>, %xmm0 # <addr>
               	seta	%al
               	movzbq	%al, %rax
               	leaq	0x1(%rdx), %rcx
               	testq	%rax, %rax
               	cmoveq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_long_f64>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	xorl	%ecx, %ecx
               	vmovsd	<rip>, %xmm0 # <addr>
               	vbroadcastsd	%xmm0, %ymm1
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm2
               	vcmpltpd	%ymm2, %ymm1, %ymm2
               	vpsubq	%ymm2, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	addq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	vmovq	(%rsi,%rax,8), %xmm0
               	vcomisd	<rip>, %xmm0 # <addr>
               	seta	%cl
               	movzbq	%cl, %rcx
               	addq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<above_long_f64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	vmovq	(%rsi,%rax,8), %xmm0
               	comisd	<rip>, %xmm0 # <addr>
               	seta	%al
               	movzbq	%al, %rax
               	addq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<upto_long_f64>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	vmovsd	<rip>, %xmm1 # <addr>
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	xorl	%ecx, %ecx
               	vmovsd	<rip>, %xmm0 # <addr>
               	vbroadcastsd	%xmm0, %ymm2
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm3
               	vcmplepd	%ymm2, %ymm3, %ymm3
               	vpsubq	%ymm3, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm2, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm2      # xmm2 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm2, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	addq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	leaq	0x1(%rdx), %rcx
               	vmovq	(%rsi,%rax,8), %xmm0
               	vcomisd	%xmm0, %xmm1
               	cmovaeq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<upto_long_f64_ref>:
               	subq	$0x18, %rsp
               	movsd	<rip>, %xmm0 # <addr>
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	leaq	0x1(%rdx), %rcx
               	vmovq	(%rsi,%rax,8), %xmm1
               	comisd	%xmm1, %xmm0
               	cmovaeq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_short_f64>:
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movq	%rdx, %rcx
               	andq	$0xffff, %rcx           # imm = 0xFFFF
               	incq	%rcx
               	vmovq	(%rsi,%rax,8), %xmm0
               	comisd	<rip>, %xmm0 # <addr>
               	cmovaq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	movq	%rdx, %rax
               	retq

<above_short_f64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	%cs:0x8(%rsp), %rax
               	movq	%rdx, %rcx
               	andq	$0xffff, %rcx           # imm = 0xFFFF
               	incq	%rcx
               	vmovq	(%rsi,%rax,8), %xmm0
               	comisd	<rip>, %xmm0 # <addr>
               	cmovaq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<above_char_f64>:
               	movsbq	%dl, %rdx
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movsbq	%dl, %rcx
               	vmovq	(%rsi,%rax,8), %xmm0
               	comisd	<rip>, %xmm0 # <addr>
               	seta	%dl
               	movzbq	%dl, %rdx
               	addl	%ecx, %edx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movsbq	%dl, %rax
               	retq

<above_char_f64_ref>:
               	subq	$0x18, %rsp
               	movsbq	%dl, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movsbq	%dl, %rcx
               	vmovq	(%rsi,%rax,8), %xmm0
               	comisd	<rip>, %xmm0 # <addr>
               	seta	%al
               	movzbq	%al, %rax
               	leal	(%rcx,%rax), %edx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movsbq	%dl, %rax
               	addq	$0x18, %rsp
               	retq

<zeros_f32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	vmovss	<rip>, %xmm0 # <addr>
               	vbroadcastss	%xmm0, %ymm2
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm1
               	vdivps	%ymm1, %ymm1, %ymm1
               	vcmpnleps	%ymm1, %ymm2, %ymm1
               	vpsubd	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	addl	%ecx, %edx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	vmovss	(%rsi,%rax,4), %xmm0
               	vdivss	%xmm0, %xmm0, %xmm1
               	vcomiss	<rip>, %xmm1 # <addr>
               	setae	%cl
               	movzbq	%cl, %rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	addl	%ecx, %edx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<zeros_f32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movss	(%rsi,%rax,4), %xmm0
               	vdivss	%xmm0, %xmm0, %xmm1
               	comiss	<rip>, %xmm1 # <addr>
               	setae	%al
               	movzbq	%al, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	addl	%eax, %edx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<zeros_f64>:
               	movslq	%edi, %rdi
               	movslq	%edx, %rdx
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	xorl	%ecx, %ecx
               	vmovsd	<rip>, %xmm0 # <addr>
               	vbroadcastsd	%xmm0, %ymm2
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm1
               	vdivpd	%ymm1, %ymm1, %ymm1
               	vcmpnlepd	%ymm1, %ymm2, %ymm1
               	vpsubq	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	addq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	vmovq	(%rsi,%rax,8), %xmm0
               	vdivsd	%xmm0, %xmm0, %xmm1
               	vcomisd	<rip>, %xmm1 # <addr>
               	setae	%cl
               	movzbq	%cl, %rcx
               	leaq	0x1(%rdx), %r8
               	testq	%rcx, %rcx
               	cmoveq	%r8, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<zeros_f64_ref>:
               	subq	$0x18, %rsp
               	movslq	%edx, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	vmovq	(%rsi,%rax,8), %xmm0
               	vdivsd	%xmm0, %xmm0, %xmm1
               	comisd	<rip>, %xmm1 # <addr>
               	setae	%al
               	movzbq	%al, %rax
               	leaq	0x1(%rdx), %rcx
               	testq	%rax, %rax
               	cmoveq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<nonzeros_i32>:
               	movslq	%edi, %rdi
               	movslq	%edx, %rdx
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	vpxor	%xmm1, %xmm1, %xmm1
               	vpcmpeqd	%ymm2, %ymm2, %ymm2
               	vmovaps	%ymm1, %ymm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm3
               	vpcmpeqd	%ymm1, %ymm3, %ymm3
               	vpxor	%ymm2, %ymm3, %ymm3
               	vpsubd	%ymm3, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	addq	%rcx, %rdx
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	(%rsi,%rax,4), %rcx
               	leaq	0x1(%rdx), %r8
               	testq	%rcx, %rcx
               	cmovneq	%r8, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<nonzeros_i32_ref>:
               	subq	$0x18, %rsp
               	movslq	%edx, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movslq	(%rsi,%rax,4), %rax
               	leaq	0x1(%rdx), %rcx
               	testq	%rax, %rax
               	cmovneq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<pairs_i32>:
               	xorl	%eax, %eax
               	leal	-0x1(%rdi), %ecx
               	cmpl	%edi, %eax
               	jge	<addr>
               	movl	(%rsi,%rax,4), %r8d
               	movl	%ecx, %r9d
               	subl	%eax, %r9d
               	movslq	%r9d, %r9
               	cmpl	(%rsi,%r9,4), %r8d
               	setl	%r8b
               	movzbq	%r8b, %r8
               	addl	%r8d, %edx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<pairs_i32_ref>:
               	subq	$0x18, %rsp
               	leal	-0x1(%rdi), %ecx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	%cs:0x8(%rsp), %rax
               	movl	(%rsi,%rax,4), %r8d
               	movl	%ecx, %r9d
               	subl	%eax, %r9d
               	movslq	%r9d, %rax
               	cmpl	(%rsi,%rax,4), %r8d
               	setl	%al
               	movzbq	%al, %rax
               	addl	%eax, %edx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<twos_i32>:
               	movslq	%edx, %rdx
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	leaq	0x2(%rdx), %rcx
               	cmpl	$0x3, (%rsi,%rax,4)
               	cmovgq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<twos_i32_ref>:
               	subq	$0x18, %rsp
               	movslq	%edx, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	leaq	0x2(%rdx), %rcx
               	cmpl	$0x3, (%rsi,%rax,4)
               	cmovgq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<below_start_i32>:
               	movslq	%edx, %rdx
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	leaq	0x1(%rdx), %rcx
               	cmpl	%edx, (%rsi,%rax,4)
               	cmovlq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<below_start_i32_ref>:
               	subq	$0x18, %rsp
               	movslq	%edx, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	leaq	0x1(%rdx), %rcx
               	cmpl	%edx, (%rsi,%rax,4)
               	cmovlq	%rcx, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<wide_count>:
               	xorl	%eax, %eax
               	cmpq	%rdi, %rax
               	jae	<addr>
               	cmpl	$0x3, (%rsi,%rax,4)
               	setg	%cl
               	movzbq	%cl, %rcx
               	addq	%rcx, %rdx
               	incq	%rax
               	cmpq	%rdi, %rax
               	jb	<addr>
               	movq	%rdx, %rax
               	retq

<low_count>:
               	xorl	%eax, %eax
               	cmpq	$0x10, %rdi
               	jb	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm1
               	vpcmpgtd	<rip>, %ymm1, %ymm1 # <addr>
               	vpsubd	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	addl	%ecx, %edx
               	vzeroupper
               	cmpq	%rdi, %rax
               	jae	<addr>
               	cmpl	$0x3, %cs:(%rsi,%rax,4)
               	setg	%cl
               	movzbq	%cl, %rcx
               	addl	%ecx, %edx
               	incq	%rax
               	cmpq	%rdi, %rax
               	jb	<addr>
               	movq	%rdx, %rax
               	retq

<last_unequal_i32>:
               	movslq	%edx, %rdx
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	(%rsi,%rax,4), %rcx
               	cmpl	%edx, %ecx
               	cmovneq	%rcx, %rdx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<last_unequal_i32_ref>:
               	subq	$0x18, %rsp
               	movslq	%edx, %rdx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movslq	(%rsi,%rax,4), %rax
               	cmpl	%edx, %eax
               	cmovneq	%rax, %rdx
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<half_largest_i32>:
               	xorl	%eax, %eax
               	jmp	<addr>
               	incq	%rax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	(%rsi,%rax,4), %rcx
               	cmpl	%edx, %ecx
               	jle	<addr>
               	movq	%rcx, %rdx
               	shrq	$0x3f, %rdx
               	addq	%rcx, %rdx
               	sarq	%rdx
               	jmp	<addr>
               	movq	%rdx, %rax
               	retq

<half_largest_i32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movl	%cs:0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	0x8(%rsp), %rax
               	movslq	(%rsi,%rax,4), %rax
               	cmpl	%edx, %eax
               	jle	<addr>
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	leaq	(%rax,%rcx), %rdx
               	sarq	%rdx
               	jmp	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<range_i32>:
               	movslq	%edi, %rdi
               	movslq	(%rsi), %rax
               	movl	$0x1, %ecx
               	cmpl	$0x1, %edi
               	setg	%r8b
               	movzbq	%r8b, %r8
               	leaq	-0x1(%rdi), %rdx
               	cmpq	$0x10, %rdx
               	setae	%r9b
               	movzbq	%r9b, %r9
               	andq	%r9, %r8
               	testq	%r8, %r8
               	je	<addr>
               	andq	$-0x8, %rdx
               	movq	%rdx, %r8
               	shlq	$0x2, %r8
               	leaq	0x4(%rsi), %r9
               	leaq	0x1(%rdx), %rcx
               	xorl	%edx, %edx
               	vpbroadcastd	<rip>, %ymm0 # <addr>
               	vpbroadcastd	<rip>, %ymm1 # <addr>
               	leaq	(%r9,%rdx), %r10
               	vmovups	(%r10), %ymm2
               	vpmaxsd	%ymm2, %ymm0, %ymm0
               	vpminsd	%ymm2, %ymm1, %ymm1
               	addq	$0x20, %rdx
               	cmpq	%r8, %rdx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpmaxsd	%xmm0, %xmm2, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm2      # xmm2 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpmaxsd	%xmm2, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm2      # xmm2 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpmaxsd	%xmm2, %xmm0, %xmm0
               	vmovd	%xmm0, %r8d
               	movslq	%r8d, %r8
               	cmpl	%eax, %r8d
               	cmovleq	%rax, %r8
               	vmovdqa	%xmm1, %xmm0
               	vextracti128	$0x1, %ymm1, %xmm1
               	vpminsd	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpminsd	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpminsd	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %edx
               	movslq	%edx, %rdx
               	cmpl	%eax, %edx
               	cmovgeq	%rax, %rdx
               	movq	%r8, %rax
               	vzeroupper
               	cmpl	%edi, %ecx
               	jge	<addr>
               	movslq	(%rsi,%rcx,4), %r8
               	cmpl	%edx, %r8d
               	cmovlq	%r8, %rdx
               	cmpl	%eax, %r8d
               	cmovgq	%r8, %rax
               	incq	%rcx
               	cmpl	%edi, %ecx
               	jl	<addr>
               	subl	%edx, %eax
               	retq
               	movq	%rax, %rdx
               	jmp	<addr>

<highs_i32>:
               	movq	$-0x3e8, %rax           # imm = 0xFC18
               	xorl	%ecx, %ecx
               	cmpl	%edi, %ecx
               	jge	<addr>
               	movslq	%cs:(%rsi,%rcx,4), %r8
               	cmpl	%eax, %r8d
               	cmovgq	%r8, %rax
               	movl	%eax, (%rdx,%rcx,4)
               	incq	%rcx
               	cmpl	%edi, %ecx
               	jl	<addr>
               	retq

<where_i32>:
               	movq	$-0x3e8, %rdx           # imm = 0xFC18
               	movq	$-0x1, %rax
               	xorl	%ecx, %ecx
               	cmpl	%edi, %ecx
               	jge	<addr>
               	movslq	(%rsi,%rcx,4), %r8
               	cmpl	%edx, %r8d
               	cmovgq	%rcx, %rax
               	cmovgq	%r8, %rdx
               	incq	%rcx
               	cmpl	%edi, %ecx
               	jl	<addr>
               	retq

<main>:
               	subq	$0x360, %rsp            # imm = 0x360
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%rbp
               	pushq	%rbx
               	movq	$-0x1, %r14
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, 0x330(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	nopl	(%rax)
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %rbp
               	movsbq	%bpl, %r13
               	movq	%r14, %rdi
               	movq	%rbp, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movsbq	%al, %r15
               	movq	%r14, %rdi
               	movq	%rbp, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movsbq	%al, %r8
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%r14d
               	cmpl	$0x46, %r14d
               	jle	<addr>
               	movq	$-0x1, %r14
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, %cs:0x330(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %rbp
               	movsbq	%bpl, %r13
               	movq	%r14, %rdi
               	movq	%rbp, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movsbq	%al, %r15
               	movq	%r14, %rdi
               	movq	%rbp, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movsbq	%al, %r8
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%r14d
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %r14d
               	jle	<addr>
               	movq	$-0x1, %r14
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, 0x330(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %rbp
               	movsbq	%bpl, %r13
               	movq	%r14, %rdi
               	movq	%rbp, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movsbq	%al, %r15
               	movq	%r14, %rdi
               	movq	%rbp, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movsbq	%al, %r8
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	nopl	(%rax)
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%r14d
               	cmpl	$0x46, %r14d
               	jle	<addr>
               	movq	$-0x1, %r14
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, %cs:0x330(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %rbp
               	movsbq	%bpl, %r13
               	movq	%r14, %rdi
               	movq	%rbp, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movsbq	%al, %r15
               	movq	%r14, %rdi
               	movq	%rbp, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movsbq	%al, %r8
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%r14d
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %r14d
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, 0x330(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	andq	$0xff, %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	andq	$0xff, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	andq	$0xff, %rax
               	nopl	(%rax,%rax)
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, 0x330(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	andq	$0xff, %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	andq	$0xff, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	andq	$0xff, %rax
               	nopw	(%rax,%rax)
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, 0x330(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	andq	$0xff, %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	andq	$0xff, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	andq	$0xff, %rax
               	nopw	(%rax,%rax)
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, 0x330(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	andq	$0xff, %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	andq	$0xff, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	andq	$0xff, %rax
               	nopw	(%rax,%rax)
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movw	%ax, 0x2e8(%rsp,%rcx,2)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movswq	%r14w, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movswq	%ax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movswq	%ax, %r8
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	nopl	(%rax)
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movw	%ax, %cs:0x2e8(%rsp,%rcx,2)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movswq	%r14w, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movswq	%ax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movswq	%ax, %r8
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopl	(%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movw	%ax, 0x2e8(%rsp,%rcx,2)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movswq	%r14w, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movswq	%ax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movswq	%ax, %r8
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	nopl	(%rax)
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movw	%ax, %cs:0x2e8(%rsp,%rcx,2)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movswq	%r14w, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movswq	%ax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movswq	%ax, %r8
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopl	(%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movw	%ax, 0x2e8(%rsp,%rcx,2)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	andq	$0xffff, %r14           # imm = 0xFFFF
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	andq	$0xffff, %r15           # imm = 0xFFFF
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	andq	$0xffff, %rax           # imm = 0xFFFF
               	nopl	(%rax,%rax)
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movw	%ax, 0x2e8(%rsp,%rcx,2)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	andq	$0xffff, %r14           # imm = 0xFFFF
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	andq	$0xffff, %r15           # imm = 0xFFFF
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	andq	$0xffff, %rax           # imm = 0xFFFF
               	nopl	(%rax,%rax)
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movw	%ax, 0x2e8(%rsp,%rcx,2)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	andq	$0xffff, %r14           # imm = 0xFFFF
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	andq	$0xffff, %r15           # imm = 0xFFFF
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	andq	$0xffff, %rax           # imm = 0xFFFF
               	nopl	(%rax,%rax)
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movw	%ax, 0x2e8(%rsp,%rcx,2)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	andq	$0xffff, %r14           # imm = 0xFFFF
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	andq	$0xffff, %r15           # imm = 0xFFFF
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	andq	$0xffff, %rax           # imm = 0xFFFF
               	nopl	(%rax,%rax)
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movl	%eax, 0x260(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movslq	%r14d, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r8
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movl	%eax, 0x260(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movslq	%r14d, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r8
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movl	%eax, 0x260(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movslq	%r14d, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r8
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movl	%eax, 0x260(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movslq	%r14d, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r8
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movl	%eax, 0x260(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movl	%eax, 0x260(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movl	%eax, 0x260(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movl	%eax, 0x260(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movq	%rax, 0x148(%rsp,%rcx,8)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r8
               	cmpq	%r8, %r15
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movq	%rax, 0x148(%rsp,%rcx,8)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r8
               	cmpq	%r8, %r15
               	jne	<addr>
               	incq	%rbx
               	nopw	(%rax,%rax)
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movq	%rax, %cs:0x148(%rsp,%rcx,8)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	%cs:(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r8
               	cmpq	%r8, %r15
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movq	%rax, 0x148(%rsp,%rcx,8)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r8
               	cmpq	%r8, %r15
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movq	%rax, 0x148(%rsp,%rcx,8)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r8
               	cmpq	%r8, %r15
               	jne	<addr>
               	incq	%rbx
               	nopw	(%rax,%rax)
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movq	%rax, %cs:0x148(%rsp,%rcx,8)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	%cs:(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r8
               	cmpq	%r8, %r15
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movq	%rax, 0x148(%rsp,%rcx,8)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r8
               	cmpq	%r8, %r15
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movq	%rax, 0x148(%rsp,%rcx,8)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r8
               	cmpq	%r8, %r15
               	jne	<addr>
               	incq	%rbx
               	nopw	(%rax,%rax)
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, %cs:0x330(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	%cs:(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	nopl	(%rax,%rax)
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, 0x330(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, 0x330(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %rax
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	leaq	(%rax,%rcx), %r14
               	sarq	%r14
               	movslq	%r14d, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r8
               	nopw	(%rax,%rax)
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, 0x330(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %rax
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	leaq	(%rax,%rcx), %r14
               	sarq	%r14
               	movslq	%r14d, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r8
               	nopw	(%rax,%rax)
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, 0x330(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r8
               	cmpq	%r8, %r15
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, 0x330(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r8
               	cmpq	%r8, %r15
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, 0x330(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	andq	$0xffff, %r14           # imm = 0xFFFF
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	andq	$0xffff, %r15           # imm = 0xFFFF
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	andq	$0xffff, %rax           # imm = 0xFFFF
               	nopw	(%rax,%rax)
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, 0x330(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movsbq	%r14b, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movsbq	%al, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movsbq	%al, %r8
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	nopl	(%rax,%rax)
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, %cs:0x330(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	%cs:(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	nopl	(%rax,%rax)
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, 0x330(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, 0x330(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %rax
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	leaq	(%rax,%rcx), %r14
               	sarq	%r14
               	movslq	%r14d, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r8
               	nopw	(%rax,%rax)
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, 0x330(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %rax
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	leaq	(%rax,%rcx), %r14
               	sarq	%r14
               	movslq	%r14d, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r8
               	nopw	(%rax,%rax)
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, 0x330(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r8
               	cmpq	%r8, %r15
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, 0x330(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r8
               	cmpq	%r8, %r15
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, 0x330(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	andq	$0xffff, %r14           # imm = 0xFFFF
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	andq	$0xffff, %r15           # imm = 0xFFFF
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	andq	$0xffff, %rax           # imm = 0xFFFF
               	nopw	(%rax,%rax)
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, 0x330(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movsbq	%r14b, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movsbq	%al, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movsbq	%al, %r8
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	nopl	(%rax,%rax)
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movw	%ax, %cs:0x2e8(%rsp,%rcx,2)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	%cs:(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	nopl	(%rax,%rax)
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movw	%ax, 0x2e8(%rsp,%rcx,2)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movw	%ax, 0x2e8(%rsp,%rcx,2)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %rax
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	leaq	(%rax,%rcx), %r14
               	sarq	%r14
               	movslq	%r14d, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r8
               	nopl	(%rax,%rax)
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movw	%ax, 0x2e8(%rsp,%rcx,2)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %rax
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	leaq	(%rax,%rcx), %r14
               	sarq	%r14
               	movslq	%r14d, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r8
               	nopl	(%rax,%rax)
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movw	%ax, 0x2e8(%rsp,%rcx,2)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r8
               	cmpq	%r8, %r15
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movw	%ax, 0x2e8(%rsp,%rcx,2)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r8
               	cmpq	%r8, %r15
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movw	%ax, 0x2e8(%rsp,%rcx,2)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	andq	$0xffff, %r14           # imm = 0xFFFF
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	andq	$0xffff, %r15           # imm = 0xFFFF
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	andq	$0xffff, %rax           # imm = 0xFFFF
               	nopl	(%rax,%rax)
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movw	%ax, 0x2e8(%rsp,%rcx,2)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movsbq	%r14b, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movsbq	%al, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movsbq	%al, %r8
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	nopl	(%rax)
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movw	%ax, %cs:0x2e8(%rsp,%rcx,2)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	%cs:(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	nopl	(%rax,%rax)
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movw	%ax, 0x2e8(%rsp,%rcx,2)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movw	%ax, 0x2e8(%rsp,%rcx,2)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %rax
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	leaq	(%rax,%rcx), %r14
               	sarq	%r14
               	movslq	%r14d, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r8
               	nopl	(%rax,%rax)
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movw	%ax, 0x2e8(%rsp,%rcx,2)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %rax
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	leaq	(%rax,%rcx), %r14
               	sarq	%r14
               	movslq	%r14d, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r8
               	nopl	(%rax,%rax)
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movw	%ax, 0x2e8(%rsp,%rcx,2)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r8
               	cmpq	%r8, %r15
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movw	%ax, 0x2e8(%rsp,%rcx,2)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r8
               	cmpq	%r8, %r15
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movw	%ax, 0x2e8(%rsp,%rcx,2)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	andq	$0xffff, %r14           # imm = 0xFFFF
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	andq	$0xffff, %r15           # imm = 0xFFFF
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	andq	$0xffff, %rax           # imm = 0xFFFF
               	nopl	(%rax,%rax)
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movw	%ax, 0x2e8(%rsp,%rcx,2)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movsbq	%r14b, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movsbq	%al, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movsbq	%al, %r8
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	nopl	(%rax)
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movl	%eax, %cs:0x260(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	%cs:(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	nopl	(%rax,%rax)
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movl	%eax, 0x260(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movl	%eax, 0x260(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %rax
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	leaq	(%rax,%rcx), %r14
               	sarq	%r14
               	movslq	%r14d, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r8
               	nopw	(%rax,%rax)
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movl	%eax, 0x260(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %rax
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	leaq	(%rax,%rcx), %r14
               	sarq	%r14
               	movslq	%r14d, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r8
               	nopw	(%rax,%rax)
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movl	%eax, 0x260(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r8
               	cmpq	%r8, %r15
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movl	%eax, 0x260(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r8
               	cmpq	%r8, %r15
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movl	%eax, 0x260(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	andq	$0xffff, %r14           # imm = 0xFFFF
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	andq	$0xffff, %r15           # imm = 0xFFFF
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	andq	$0xffff, %rax           # imm = 0xFFFF
               	nopw	(%rax,%rax)
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movl	%eax, 0x260(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movsbq	%r14b, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movsbq	%al, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movsbq	%al, %r8
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	nopl	(%rax,%rax)
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movl	%eax, %cs:0x260(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	%cs:(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	nopl	(%rax,%rax)
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movl	%eax, 0x260(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movl	%eax, 0x260(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %rax
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	leaq	(%rax,%rcx), %r14
               	sarq	%r14
               	movslq	%r14d, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r8
               	nopw	(%rax,%rax)
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movl	%eax, 0x260(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %rax
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	leaq	(%rax,%rcx), %r14
               	sarq	%r14
               	movslq	%r14d, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r8
               	nopw	(%rax,%rax)
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movl	%eax, 0x260(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r8
               	cmpq	%r8, %r15
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movl	%eax, 0x260(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r8
               	cmpq	%r8, %r15
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movl	%eax, 0x260(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	andq	$0xffff, %r14           # imm = 0xFFFF
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	andq	$0xffff, %r15           # imm = 0xFFFF
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	andq	$0xffff, %rax           # imm = 0xFFFF
               	nopw	(%rax,%rax)
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movl	%eax, 0x260(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movsbq	%r14b, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movsbq	%al, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movsbq	%al, %r8
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	nopl	(%rax,%rax)
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movq	%rax, %cs:0x148(%rsp,%rcx,8)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	%cs:(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	nopl	(%rax,%rax)
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movq	%rax, 0x148(%rsp,%rcx,8)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movq	%rax, 0x148(%rsp,%rcx,8)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	%cs:(%rax,%rbx,8), %rax
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	leaq	(%rax,%rcx), %r14
               	sarq	%r14
               	movslq	%r14d, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r8
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movq	%rax, 0x148(%rsp,%rcx,8)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	%cs:(%rax,%rbx,8), %rax
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	leaq	(%rax,%rcx), %r14
               	sarq	%r14
               	movslq	%r14d, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r8
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movq	%rax, 0x148(%rsp,%rcx,8)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r8
               	cmpq	%r8, %r15
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movq	%rax, 0x148(%rsp,%rcx,8)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r8
               	cmpq	%r8, %r15
               	jne	<addr>
               	incq	%rbx
               	nopw	(%rax,%rax)
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movq	%rax, %cs:0x148(%rsp,%rcx,8)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	andq	$0xffff, %r14           # imm = 0xFFFF
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	andq	$0xffff, %r15           # imm = 0xFFFF
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	andq	$0xffff, %rax           # imm = 0xFFFF
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	nopl	(%rax)
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movq	%rax, %cs:0x148(%rsp,%rcx,8)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movsbq	%r14b, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movsbq	%al, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movsbq	%al, %r8
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopl	(%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movq	%rax, 0x148(%rsp,%rcx,8)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movq	%rax, 0x148(%rsp,%rcx,8)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movq	%rax, 0x148(%rsp,%rcx,8)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	%cs:(%rax,%rbx,8), %rax
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	leaq	(%rax,%rcx), %r14
               	sarq	%r14
               	movslq	%r14d, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r8
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movq	%rax, 0x148(%rsp,%rcx,8)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	%cs:(%rax,%rbx,8), %rax
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	leaq	(%rax,%rcx), %r14
               	sarq	%r14
               	movslq	%r14d, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r8
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movq	%rax, 0x148(%rsp,%rcx,8)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r8
               	cmpq	%r8, %r15
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movq	%rax, 0x148(%rsp,%rcx,8)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r8
               	cmpq	%r8, %r15
               	jne	<addr>
               	incq	%rbx
               	nopw	(%rax,%rax)
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movq	%rax, %cs:0x148(%rsp,%rcx,8)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	andq	$0xffff, %r14           # imm = 0xFFFF
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	andq	$0xffff, %r15           # imm = 0xFFFF
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	andq	$0xffff, %rax           # imm = 0xFFFF
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	nopl	(%rax)
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movq	%rax, %cs:0x148(%rsp,%rcx,8)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movsbq	%r14b, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movsbq	%al, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movsbq	%al, %r8
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopl	(%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rax, %xmm0
               	movss	%xmm0, 0x260(%rsp,%rcx,4)
               	incq	%rcx
               	nopl	(%rax,%rax)
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	leaq	0x260(%rsp), %r8
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rax, %xmm0
               	movss	%xmm0, 0x260(%rsp,%rcx,4)
               	incq	%rcx
               	nopl	(%rax,%rax)
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	leaq	0x260(%rsp), %r8
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rax, %xmm0
               	movss	%xmm0, 0x260(%rsp,%rcx,4)
               	incq	%rcx
               	nopl	(%rax,%rax)
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	leaq	0x260(%rsp), %r8
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %rax
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	leaq	(%rax,%rcx), %r14
               	sarq	%r14
               	movslq	%r14d, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r8
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rax, %xmm0
               	movss	%xmm0, 0x260(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	leaq	0x260(%rsp), %r8
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %rax
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	leaq	(%rax,%rcx), %r14
               	sarq	%r14
               	movslq	%r14d, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r8
               	nopw	(%rax,%rax)
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rax, %xmm0
               	movss	%xmm0, 0x260(%rsp,%rcx,4)
               	incq	%rcx
               	nopl	(%rax,%rax)
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	leaq	0x260(%rsp), %r8
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r8
               	cmpq	%r8, %r15
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rax, %xmm0
               	movss	%xmm0, 0x260(%rsp,%rcx,4)
               	incq	%rcx
               	nopl	(%rax,%rax)
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	leaq	0x260(%rsp), %r8
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r8
               	cmpq	%r8, %r15
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rax, %xmm0
               	movss	%xmm0, 0x260(%rsp,%rcx,4)
               	incq	%rcx
               	nopl	(%rax,%rax)
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	leaq	0x260(%rsp), %r8
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	andq	$0xffff, %r14           # imm = 0xFFFF
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	andq	$0xffff, %r15           # imm = 0xFFFF
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	andq	$0xffff, %rax           # imm = 0xFFFF
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rax, %xmm0
               	movss	%xmm0, 0x260(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	leaq	0x260(%rsp), %r8
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movsbq	%r14b, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movsbq	%al, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movsbq	%al, %r8
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	nopl	(%rax,%rax)
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rax, %xmm0
               	movsd	%xmm0, 0x148(%rsp,%rcx,8)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	leaq	0x148(%rsp), %r8
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rax, %xmm0
               	movsd	%xmm0, 0x148(%rsp,%rcx,8)
               	incq	%rcx
               	nopl	(%rax,%rax)
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	leaq	0x148(%rsp), %r8
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rax, %xmm0
               	movsd	%xmm0, 0x148(%rsp,%rcx,8)
               	incq	%rcx
               	nopl	(%rax,%rax)
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	leaq	0x148(%rsp), %r8
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %rax
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	leaq	(%rax,%rcx), %r14
               	sarq	%r14
               	movslq	%r14d, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r8
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rax, %xmm0
               	movsd	%xmm0, 0x148(%rsp,%rcx,8)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	leaq	0x148(%rsp), %r8
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %rax
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	leaq	(%rax,%rcx), %r14
               	sarq	%r14
               	movslq	%r14d, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r8
               	nopw	(%rax,%rax)
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rax, %xmm0
               	movsd	%xmm0, 0x148(%rsp,%rcx,8)
               	incq	%rcx
               	nopl	(%rax,%rax)
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	leaq	0x148(%rsp), %r8
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r8
               	cmpq	%r8, %r15
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rax, %xmm0
               	movsd	%xmm0, 0x148(%rsp,%rcx,8)
               	incq	%rcx
               	nopl	(%rax,%rax)
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	leaq	0x148(%rsp), %r8
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r8
               	cmpq	%r8, %r15
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rax, %xmm0
               	movsd	%xmm0, 0x148(%rsp,%rcx,8)
               	incq	%rcx
               	nopl	(%rax,%rax)
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	leaq	0x148(%rsp), %r8
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	andq	$0xffff, %r14           # imm = 0xFFFF
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	andq	$0xffff, %r15           # imm = 0xFFFF
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	andq	$0xffff, %rax           # imm = 0xFFFF
               	cmpl	%eax, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rax, %xmm0
               	movsd	%xmm0, 0x148(%rsp,%rcx,8)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	leaq	0x148(%rsp), %r8
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movsbq	%r14b, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movsbq	%al, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movsbq	%al, %r8
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	nopl	(%rax,%rax)
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rax, %xmm0
               	movss	%xmm0, 0x260(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	leaq	0x260(%rsp), %r8
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	movq	%rbp, %rdi
               	movq	%rbx, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r14
               	movq	%rbp, %rdi
               	movq	%rbx, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r8
               	cmpl	%r8d, %r14d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rax, %xmm0
               	movsd	%xmm0, 0x148(%rsp,%rcx,8)
               	incq	%rcx
               	nopl	(%rax,%rax)
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	leaq	0x148(%rsp), %r8
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leaq	-0x64(%rdx), %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shlq	$0x14, %rax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorq	%rdx, %rax
               	jmp	<addr>
               	movq	%rbp, %rdi
               	movq	%rbx, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r14
               	movq	%rbp, %rdi
               	movq	%rbx, %rdx
               	leaq	0x148(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r8
               	nopl	(%rax,%rax)
               	cmpl	%r8d, %r14d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movl	%eax, 0x260(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	movq	%rbp, %rdi
               	movq	%rbx, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r14
               	movq	%rbp, %rdi
               	movq	%rbx, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r8
               	cmpl	%r8d, %r14d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movl	%eax, 0x260(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	movq	%rbp, %rdi
               	movq	%rbx, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r14
               	movq	%rbp, %rdi
               	movq	%rbx, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r8
               	cmpl	%r8d, %r14d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movl	%eax, 0x260(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	movq	%rbp, %rdi
               	movq	%rbx, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r14
               	movq	%rbp, %rdi
               	movq	%rbx, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r8
               	cmpl	%r8d, %r14d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movl	%eax, 0x260(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	movq	%rbp, %rdi
               	movq	%rbx, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r14
               	movq	%rbp, %rdi
               	movq	%rbx, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r8
               	cmpl	%r8d, %r14d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movw	%ax, 0x2e8(%rsp,%rcx,2)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movslq	%r14d, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x2e8(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r8
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, 0x330(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movslq	%r14d, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x330(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r8
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movl	%eax, 0x260(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r8
               	cmpq	%r8, %r15
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movl	%eax, 0x260(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movslq	%r14d, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r8
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	movl	$0xc8, %edi
               	xorl	%eax, %eax
               	testb	$0x1, %bl
               	cmoveq	%rax, %rdi
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movl	%eax, 0x260(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x46, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0x15, %rsi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	leal	-0x64(%rdx), %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	$0x15, %rax
               	shll	$0x14, %eax
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rdx
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0x15, %rdx
               	xorl	%edx, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r14
               	movslq	%r14d, %r13
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r15
               	movq	%rbp, %rdi
               	movq	%r14, %rdx
               	leaq	0x260(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %r8
               	cmpl	%r8d, %r15d
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	xorl	%eax, %eax
               	imulq	$0x25, %rax, %rcx
               	addq	$0xb, %rcx
               	imulq	$0x288df0d, %rcx, %rdx  # imm = 0x288DF0D
               	shrq	$0x20, %rdx
               	imull	$0x65, %edx, %edx
               	subl	%edx, %ecx
               	subl	$0x32, %ecx
               	movl	%ecx, 0x30(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x46, %eax
               	jl	<addr>
               	movl	$0x1, %ebp
               	xorl	%r14d, %r14d
               	movslq	0x30(%rsp), %rbx
               	movq	%rbp, %rdi
               	leaq	0x30(%rsp), %rsi
               	leaq	0x260(%rsp), %rdx
               	callq	<addr>
               	movl	$0x0, 0x378(%rsp)
               	movq	%rbx, %r15
               	jmp	<addr>
               	movslq	0x378(%rsp), %rcx
               	movslq	0x30(%rsp,%rcx,4), %rax
               	cmpl	%r15d, %eax
               	cmovlq	%rax, %r15
               	cmpl	%ebx, %eax
               	cmovgq	%rcx, %r14
               	cmovgq	%rax, %rbx
               	cmpl	%ebx, 0x260(%rsp,%rcx,4)
               	jne	<addr>
               	movl	0x378(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x378(%rsp)
               	movl	0x378(%rsp), %eax
               	cmpl	%ebp, %eax
               	jl	<addr>
               	movq	%rbp, %rdi
               	leaq	0x30(%rsp), %rsi
               	callq	<addr>
               	subl	%r15d, %ebx
               	nopw	(%rax,%rax)
               	cmpl	%ebx, %eax
               	jne	<addr>
               	movq	%rbp, %rdi
               	leaq	0x30(%rsp), %rsi
               	callq	<addr>
               	cmpl	%r14d, %eax
               	jne	<addr>
               	movq	%rbp, %rdi
               	leaq	0x30(%rsp), %rsi
               	movl	$0xfffffffe, %edx       # imm = 0xFFFFFFFE
               	callq	<addr>
               	movq	%rax, %rbx
               	movq	%rbp, %rdi
               	leaq	0x30(%rsp), %rsi
               	movl	$0xfffffffe, %edx       # imm = 0xFFFFFFFE
               	callq	<addr>
               	cmpq	%rbx, %rax
               	jne	<addr>
               	movq	%rbp, %rdi
               	leaq	0x30(%rsp), %rsi
               	movl	$0xfffffffe, %edx       # imm = 0xFFFFFFFE
               	callq	<addr>
               	nopl	(%rax)
               	cmpl	%ebx, %eax
               	jne	<addr>
               	incq	%rbp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movl	$0x6, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movl	$0x5, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movl	$0x4, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movl	$0x3, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movl	$0x2, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r14, %rcx
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r14, %rcx
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r14, %rcx
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r14, %rcx
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r14, %rcx
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r14, %rcx
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%rax, %r8
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movl	%r14d, %edx
               	movl	%r15d, %ecx
               	movl	%eax, %r8d
               	movq	%rbp, %rsi
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movl	%r14d, %edx
               	movl	%r15d, %ecx
               	movl	%eax, %r8d
               	movq	%rbp, %rsi
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%rax, %r8
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movl	%r14d, %edx
               	movl	%r15d, %ecx
               	movl	%eax, %r8d
               	movq	%rbp, %rsi
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movl	%r14d, %edx
               	movl	%r15d, %ecx
               	movl	%eax, %r8d
               	movq	%rbp, %rsi
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%rax, %r8
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movl	%r14d, %edx
               	movl	%r15d, %ecx
               	movl	%eax, %r8d
               	movq	%rbp, %rsi
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movl	%r14d, %edx
               	movl	%r15d, %ecx
               	movl	%eax, %r8d
               	movq	%rbp, %rsi
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%rax, %r8
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movl	%r14d, %edx
               	movl	%r15d, %ecx
               	movl	%eax, %r8d
               	movq	%rbp, %rsi
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movl	%r14d, %edx
               	movl	%r15d, %ecx
               	movl	%eax, %r8d
               	movq	%rbp, %rsi
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%rax, %r8
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movl	%r14d, %edx
               	movl	%r15d, %ecx
               	movl	%eax, %r8d
               	movq	%rbp, %rsi
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movl	%r14d, %edx
               	movl	%r15d, %ecx
               	movl	%eax, %r8d
               	movq	%rbp, %rsi
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%rax, %r8
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movl	%r14d, %edx
               	movl	%r15d, %ecx
               	movl	%eax, %r8d
               	movq	%rbp, %rsi
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movl	%r14d, %edx
               	movl	%r15d, %ecx
               	movl	%eax, %r8d
               	movq	%rbp, %rsi
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%rax, %r8
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movl	%r14d, %edx
               	movl	%r15d, %ecx
               	movl	%eax, %r8d
               	movq	%rbp, %rsi
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movl	%r14d, %edx
               	movl	%r15d, %ecx
               	movl	%eax, %r8d
               	movq	%rbp, %rsi
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%rax, %r8
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movl	%r14d, %edx
               	movl	%r15d, %ecx
               	movl	%eax, %r8d
               	movq	%rbp, %rsi
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movl	%r14d, %edx
               	movl	%r15d, %ecx
               	movl	%eax, %r8d
               	movq	%rbp, %rsi
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%rax, %r8
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movl	%r14d, %edx
               	movl	%r15d, %ecx
               	movl	%eax, %r8d
               	movq	%rbp, %rsi
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movl	%r14d, %edx
               	movl	%r15d, %ecx
               	movl	%eax, %r8d
               	movq	%rbp, %rsi
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%rax, %r8
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movl	%r14d, %edx
               	movl	%r15d, %ecx
               	movl	%eax, %r8d
               	movq	%rbp, %rsi
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movl	%r14d, %edx
               	movl	%r15d, %ecx
               	movl	%eax, %r8d
               	movq	%rbp, %rsi
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movl	%r14d, %edx
               	movl	%r15d, %ecx
               	movl	%eax, %r8d
               	movq	%rbp, %rsi
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movl	%r14d, %edx
               	movl	%r15d, %ecx
               	movl	%eax, %r8d
               	movq	%rbp, %rsi
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movl	%r14d, %edx
               	movl	%r15d, %ecx
               	movl	%eax, %r8d
               	movq	%rbp, %rsi
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movl	%r14d, %edx
               	movl	%r15d, %ecx
               	movl	%eax, %r8d
               	movq	%rbp, %rsi
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%rax, %r8
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%rax, %r8
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%rax, %r8
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%rax, %r8
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%rax, %r8
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%rax, %r8
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%rax, %r8
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%rbp, %rsi
               	movq	%rax, %r8
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%r14, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%r14, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%r14, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
               	movq	%r14, %rsi
               	movq	%r15, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x360, %rsp            # imm = 0x360
               	retq
